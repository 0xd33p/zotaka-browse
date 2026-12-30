mod document;

use serde_json::Value;
use zotaka_protocol::{
    ActionRequest, ErrorCode, HumanHelp, HumanReason, NavigationTarget, ProtocolError,
    SessionEvent, WorkerRequest, WorkerResponse,
};

use self::document::{DocumentOutcome, fetch_document};
use crate::daemon::Daemon;
use crate::handlers::PageErrors;
use crate::session::Session;

pub(super) fn apply_navigate(
    daemon: &Daemon,
    session_id: &str,
    session: &mut Session,
    action: ActionRequest,
    errors: &mut PageErrors,
) -> Result<(), ProtocolError> {
    let url = action
        .args
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            ProtocolError::new(ErrorCode::MalformedRequest, "navigate requires args.url")
        })?
        .to_owned();
    apply_navigation(
        daemon,
        session_id,
        session,
        NavigationTarget::get(url),
        errors,
    )
}

#[derive(Clone, Copy)]
pub(super) enum NavigationMode {
    Normal,
    Traverse { target: usize },
}

pub(super) fn apply_navigation(
    daemon: &Daemon,
    session_id: &str,
    session: &mut Session,
    target: NavigationTarget,
    errors: &mut PageErrors,
) -> Result<(), ProtocolError> {
    apply_navigation_mode(
        daemon,
        session_id,
        session,
        target,
        errors,
        NavigationMode::Normal,
    )
}

pub(super) fn apply_navigation_mode(
    daemon: &Daemon,
    session_id: &str,
    session: &mut Session,
    target: NavigationTarget,
    errors: &mut PageErrors,
    mode: NavigationMode,
) -> Result<(), ProtocolError> {
    let mut next_target = target;
    let mut reload_budget = 1u32;
    loop {
        let requested_url = next_target.url.clone();
        let is_post = next_target.is_post();
        let (fetch_url, reload) = match mode {
            NavigationMode::Traverse { .. } => (requested_url, false),
            NavigationMode::Normal => {
                if is_post {
                    (requested_url, false)
                } else {
                    session.state.history.resolve_navigation(&requested_url)
                }
            }
        };
        let previous_page_url = if session.url.is_empty() {
            session
                .state
                .history
                .current()
                .map(|entry| entry.url.clone())
                .unwrap_or_default()
        } else {
            session.url.clone()
        };
        let fetched = match fetch_document(
            daemon,
            session_id,
            session,
            &next_target,
            &fetch_url,
            &previous_page_url,
            is_post,
        )? {
            DocumentOutcome::Download => return Ok(()),
            DocumentOutcome::Loaded(fetched) => fetched,
        };
        let final_url = fetched.final_url;
        let body_len = fetched.body_len;
        match mode {
            NavigationMode::Normal => {
                if reload {
                    session.state.history.reload_commit(&final_url);
                } else {
                    session.state.history.push_navigation(&final_url);
                }
            }
            NavigationMode::Traverse { target } => {
                session.state.history.commit_traversal(target, &final_url);
            }
        }
        session.url = final_url.clone();
        let worker_request = WorkerRequest::Navigate {
            url: final_url,
            body: fetched.body,
            content_type: fetched.content_type,
            script_timeout_ms: daemon.config.script_timeout_ms,
            heap_max_bytes: daemon.config.js_heap_max_bytes,
            ref_floor: session.ref_floor,
        };
        let response = daemon.worker_call(session_id, session, &worker_request)?;
        session.activity.touch();
        match response {
            WorkerResponse::Navigated {
                url,
                title,
                generation,
                page_errors,
                console,
                reload: reload_requested,
            } => {
                session.url = url.clone();
                session.title = title.clone();
                session.generation = generation;
                errors.navigated(page_errors);
                let at_ms = session.origin_ms();
                let mut console_events = session
                    .diagnostics
                    .record_console(generation, &console, at_ms);
                session.pending_events.append(&mut console_events);
                session.pending_events.push(SessionEvent::Navigation {
                    revision: 0,
                    url: url.clone(),
                    title: title.clone(),
                    generation,
                });
                session.disk_bytes = session.disk_bytes.saturating_add(body_len);
                if let Some(vendor) = fetched.detected {
                    session.human_help = Some(HumanHelp {
                        reason: Some(HumanReason::Challenge),
                        vendor: Some(vendor.to_owned()),
                    });
                    return Err(ProtocolError::new(
                        ErrorCode::NeedsHuman,
                        format!("human help required: {vendor} challenge detected"),
                    )
                    .challenge(vendor));
                }
                session.human_help = None;
                if reload_requested && reload_budget > 0 {
                    reload_budget -= 1;
                    next_target = NavigationTarget::get(url);
                    continue;
                }
                return Ok(());
            }
            other => {
                return Err(ProtocolError::new(
                    ErrorCode::Internal,
                    format!("unexpected worker response: {other:?}"),
                )
                .with_context(Some(session_id), session.generation));
            }
        }
    }
}
