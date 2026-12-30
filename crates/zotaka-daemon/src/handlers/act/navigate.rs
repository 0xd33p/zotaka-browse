use std::time::Instant;

use serde_json::Value;
use url::Url;
use zotaka_protocol::{
    ActionRequest, ErrorCode, HumanHelp, HumanReason, NavigationTarget, ProtocolError,
    SessionEvent, WorkerRequest, WorkerResponse, header_value,
};

use crate::challenge;
use crate::daemon::Daemon;
use crate::diagnostics::NetworkCall;
use crate::fetch::{self, FetchCookies, FetchMethod, FetchOptions, prepare_body};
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

pub(super) fn apply_navigation(
    daemon: &Daemon,
    session_id: &str,
    session: &mut Session,
    target: NavigationTarget,
    errors: &mut PageErrors,
) -> Result<(), ProtocolError> {
    let mut next_target = target;
    let mut reload_budget = 1u32;
    loop {
        let requested_url = next_target.url.clone();
        let is_post = next_target.is_post();
        let (fetch_url, reload) = if is_post {
            (requested_url, false)
        } else {
            session.state.history.resolve_navigation(&requested_url)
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
        let method = if is_post {
            FetchMethod::Post
        } else {
            FetchMethod::Get
        };
        let prepared = prepare_body(
            method,
            next_target.body.as_deref(),
            next_target.content_type.as_deref(),
            &next_target.parts,
            &session.uploads,
            daemon.config.max_request_body_bytes,
        )?;
        let cookies = FetchCookies {
            jar: session.state.cookies.clone(),
            top_level: true,
            site_source: previous_page_url,
        };
        let request_id = session.activity.begin(&fetch_url);
        let started = Instant::now();
        let fetched = fetch::fetch_resource(
            &fetch_url,
            cookies,
            FetchOptions {
                method,
                body: prepared.bytes.as_deref(),
                content_type: prepared.content_type.as_deref(),
                headers: &[],
                accept_language: &daemon.config.accept_language,
                max_body_bytes: None,
            },
        );
        session.activity.finish(request_id);
        fetched.apply_cookies(&mut session.state.cookies);
        let fetched = match fetched.resource {
            Ok(fetched) => fetched,
            Err(error) => {
                session.record_network(NetworkCall {
                    method: method.as_str(),
                    kind: "document",
                    url: &fetch_url,
                    started,
                    status: 0,
                    bytes: 0,
                    error: Some(error.message.clone()),
                });
                return Err(error);
            }
        };
        let final_url = preserve_fragment(&fetch_url, &fetched.url);
        let body_len = fetched.body.len() as u64;
        let detected = challenge::detect(fetched.status, &fetched.headers, &fetched.body);
        let http_failure = !(200..300).contains(&fetched.status) && detected.is_none();
        session.record_network(NetworkCall {
            method: method.as_str(),
            kind: "document",
            url: &final_url,
            started,
            status: fetched.status,
            bytes: body_len,
            error: http_failure.then(|| format!("http status: {}", fetched.status)),
        });
        if http_failure {
            let retryable = fetched.status >= 500 || matches!(fetched.status, 408 | 429);
            return Err(ProtocolError::new(
                ErrorCode::FetchFailed,
                format!("fetch failed: http status: {}", fetched.status),
            )
            .retryable(retryable));
        }
        if detected.is_none()
            && let Some(filename) = fetch::attachment_filename(&fetched.headers, &final_url)
        {
            session.record_download(&final_url, filename, fetched.status, body_len, started);
            return Ok(());
        }
        if daemon.config.disk_max_bytes > 0
            && session.disk_bytes.saturating_add(body_len) > daemon.config.disk_max_bytes
        {
            return Err(daemon.quota_error(
                session_id,
                session.generation,
                format!(
                    "session disk quota exceeded: {} bytes requested over limit {}",
                    session.disk_bytes.saturating_add(body_len),
                    daemon.config.disk_max_bytes
                ),
            ));
        }
        if reload {
            session.state.history.reload_commit(&final_url);
        } else {
            session.state.history.push_navigation(&final_url);
        }
        session.url = final_url.clone();
        let content_type = header_value(&fetched.headers, "content-type").map(str::to_owned);
        let worker_request = WorkerRequest::Navigate {
            url: final_url,
            body: fetched.body,
            content_type,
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
                if let Some(vendor) = detected {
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

fn preserve_fragment(requested: &str, fetched: &str) -> String {
    let Ok(requested_url) = Url::parse(requested) else {
        return fetched.to_owned();
    };
    let Some(fragment) = requested_url.fragment() else {
        return fetched.to_owned();
    };
    let Ok(mut fetched_url) = Url::parse(fetched) else {
        return fetched.to_owned();
    };
    if fetched_url.fragment().is_none() {
        fetched_url.set_fragment(Some(fragment));
        return fetched_url.to_string();
    }
    fetched.to_owned()
}
