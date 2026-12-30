use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde_json::Value;
use zotaka_core::dom::NodeId;
use zotaka_protocol::{
    ErrorCode, MultipartPart, MultipartValue, NavigationMethod, NavigationTarget, ProtocolError,
    SessionOp, SessionReply,
};

use super::{ActOutcome, PageRuntime, internal_error};
use crate::host::{FetchBridge, FetchOutcome, SIGNAL_NONE, SessionBridge, WebRequest};
use crate::isolate::ActionRun;
use crate::watchdog::WatchdogToken;

const REF_ACTIONS: &[&str] = &["click", "type", "select", "check", "hover", "upload"];
const OPS: &[&str] = &[
    "click", "type", "select", "check", "hover", "scroll", "key", "upload",
];

impl PageRuntime {
    pub fn act<F, S>(
        &mut self,
        op: &str,
        reference: Option<&str>,
        args_json: &str,
        fetch: &mut F,
        session: &mut S,
    ) -> Result<ActOutcome, ProtocolError>
    where
        F: FnMut(WebRequest) -> FetchOutcome,
        S: FnMut(SessionOp) -> SessionReply,
    {
        self.host.set_fetch(Some(FetchBridge::new(fetch)));
        self.host.set_session(Some(SessionBridge::new(session)));
        let result = self.run_action(op, reference, args_json);
        self.host.set_session(None);
        self.host.set_fetch(None);
        result
    }

    fn run_action(
        &mut self,
        op: &str,
        reference: Option<&str>,
        args_json: &str,
    ) -> Result<ActOutcome, ProtocolError> {
        if !OPS.contains(&op) {
            return Err(ProtocolError::new(
                ErrorCode::Unsupported,
                format!("action is not supported: {op}"),
            ));
        }
        let target = self.prepare_target(op, reference)?;
        let target_info = target.and_then(|id| self.host.page.borrow().describe_node(id));
        self.check_actionability(op, target)?;
        self.ensure_isolate().map_err(internal_error)?;
        let signal = Arc::clone(&self.host.signal);
        signal.store(SIGNAL_NONE, Ordering::SeqCst);
        let handle = target.map_or(-1, |id| id.0 as i32);
        let timeout_ms = u64::from(self.settings.timeout_ms);
        let outcome = {
            let Some(state) = self.isolate.as_mut() else {
                return Err(internal_error("isolate is unavailable".to_owned()));
            };
            let token = WatchdogToken::new(state.handle());
            self.watchdog.arm(token, timeout_ms, Arc::clone(&signal));
            let run = state.run_action(&self.host, op, handle, args_json);
            let checkpoint = match run {
                ActionRun::Json(_) | ActionRun::Error(_) => state.checkpoint(&self.host),
                ActionRun::Terminated(_) => None,
            };
            (run, checkpoint)
        };
        self.watchdog.disarm();
        let (run, checkpoint) = outcome;
        let json = match run {
            ActionRun::Terminated(terminated) => {
                self.handle_termination(terminated);
                return Err(ProtocolError::new(
                    ErrorCode::Timeout,
                    format!(
                        "action {op} exceeded the script time limit of {} ms",
                        self.settings.timeout_ms
                    ),
                ));
            }
            ActionRun::Error(error) => {
                self.host.record_error(error.clone());
                if let Some(terminated) = checkpoint {
                    self.handle_termination(terminated);
                }
                return Err(ProtocolError::new(ErrorCode::Internal, error.message));
            }
            ActionRun::Json(json) => json,
        };
        if let Some(terminated) = checkpoint {
            self.handle_termination(terminated);
            return Err(ProtocolError::new(
                ErrorCode::Timeout,
                format!("action {op} microtask checkpoint timed out"),
            ));
        }
        let result = parse_action_result(&json)?;
        self.flush_lifecycle();
        self.drain_timers();
        self.flush_lifecycle();
        let reload = self.host.take_reload_request();
        let navigation = result.navigation;
        Ok(ActOutcome {
            navigation,
            reload,
            page_errors: self.host.page_errors(),
            target: target_info,
        })
    }

    fn prepare_target(
        &self,
        op: &str,
        reference: Option<&str>,
    ) -> Result<Option<NodeId>, ProtocolError> {
        if REF_ACTIONS.contains(&op) {
            let reference = reference.ok_or_else(|| {
                ProtocolError::new(ErrorCode::MalformedRequest, format!("{op} requires a ref"))
            })?;
            let page = self.host.page.borrow();
            return page.resolve_ref(reference).map(Some);
        }
        match reference {
            Some(reference) => {
                let page = self.host.page.borrow();
                page.resolve_ref(reference).map(Some)
            }
            None => Ok(None),
        }
    }

    fn check_actionability(
        &mut self,
        op: &str,
        target: Option<NodeId>,
    ) -> Result<(), ProtocolError> {
        let Some(target) = target else {
            return Ok(());
        };
        if matches!(op, "click" | "type" | "select" | "check" | "upload") {
            let page = self.host.page.borrow();
            if page.effective_disabled(target) {
                let generation = page.generation();
                return Err(ProtocolError::new(
                    ErrorCode::Disabled,
                    format!("target is disabled in generation {generation}"),
                )
                .generation(generation));
            }
        }
        if op == "click" {
            let mut page = self.host.page.borrow_mut();
            let generation = page.generation();
            if page.layout_box(target).is_none() {
                return Err(ProtocolError::new(
                    ErrorCode::NotFound,
                    "click target has no layout box".to_owned(),
                )
                .generation(generation));
            }
            if let Some(covering) = page.covering_element(target)
                && let Some(name) = page.dom().local_name(covering)
            {
                return Err(ProtocolError::new(
                    ErrorCode::Covered,
                    format!("target is covered by <{name}>"),
                )
                .generation(generation));
            }
        }
        Ok(())
    }
}

struct ActionResult {
    navigation: Option<NavigationTarget>,
}

fn parse_action_result(json: &str) -> Result<ActionResult, ProtocolError> {
    let value: Value = serde_json::from_str(json).map_err(|error| {
        ProtocolError::new(
            ErrorCode::Internal,
            format!("action returned invalid result: {error}"),
        )
    })?;
    let ok = value.get("ok").and_then(Value::as_bool).unwrap_or(false);
    if !ok {
        let code = value
            .get("code")
            .and_then(Value::as_str)
            .and_then(ErrorCode::from_name)
            .unwrap_or(ErrorCode::Internal);
        let message = value
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("action failed")
            .to_owned();
        return Err(ProtocolError::new(code, message));
    }
    let navigation = match value.get("navigation").and_then(Value::as_str) {
        Some(url) => {
            let method = value
                .get("method")
                .and_then(Value::as_str)
                .and_then(|method| {
                    if method.eq_ignore_ascii_case("POST") {
                        Some(NavigationMethod::Post)
                    } else if method.eq_ignore_ascii_case("GET") {
                        Some(NavigationMethod::Get)
                    } else {
                        None
                    }
                })
                .unwrap_or(NavigationMethod::Get);
            Some(match method {
                NavigationMethod::Post => {
                    if let Some(parts) = value.get("multipart") {
                        NavigationTarget::post_multipart(
                            url.to_owned(),
                            parse_multipart_parts(parts)?,
                        )
                    } else {
                        let body = value
                            .get("body")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned();
                        let content_type = value
                            .get("contentType")
                            .and_then(Value::as_str)
                            .unwrap_or("application/x-www-form-urlencoded")
                            .to_owned();
                        NavigationTarget::post(url, body, content_type)
                    }
                }
                NavigationMethod::Get => NavigationTarget::get(url),
            })
        }
        None => None,
    };
    Ok(ActionResult { navigation })
}

fn parse_multipart_parts(value: &Value) -> Result<Vec<MultipartPart>, ProtocolError> {
    let entries = value.as_array().ok_or_else(|| {
        ProtocolError::new(
            ErrorCode::Internal,
            "action returned invalid multipart parts",
        )
    })?;
    let mut parts = Vec::with_capacity(entries.len());
    for entry in entries {
        let name = entry
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                ProtocolError::new(ErrorCode::Internal, "multipart part is missing a name")
            })?
            .to_owned();
        let part_value = match entry.get("kind").and_then(Value::as_str) {
            Some("text") => MultipartValue::Text(
                entry
                    .get("value")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            ),
            Some("file") => MultipartValue::File {
                id: entry.get("id").and_then(Value::as_u64).ok_or_else(|| {
                    ProtocolError::new(ErrorCode::Internal, "multipart file part is missing an id")
                })?,
            },
            _ => {
                return Err(ProtocolError::new(
                    ErrorCode::Internal,
                    "multipart part has an unknown kind",
                ));
            }
        };
        parts.push(MultipartPart {
            name,
            value: part_value,
        });
    }
    Ok(parts)
}
