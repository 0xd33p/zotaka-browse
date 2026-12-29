use std::time::Instant;

use serde_json::Value;
use url::Url;
use zotaka_protocol::{
    ActionRequest, ErrorCode, ProtocolError, SessionEvent, WorkerRequest, WorkerResponse,
};

use crate::daemon::Daemon;
use crate::diagnostics::NetworkCall;
use crate::fetch;
use crate::handlers::PageErrors;
use crate::session::Session;
use crate::state::same_site;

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
    let mut next_url = url;
    let mut reload_budget = 1u32;
    loop {
        let (fetch_url, reload) = session.state.history.resolve_navigation(&next_url);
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
        let same_site_request =
            !previous_page_url.is_empty() && same_site(&previous_page_url, &fetch_url);
        let cookie_header = session
            .state
            .cookie_header(&fetch_url, true, same_site_request);
        let request_id = session.activity.begin(&fetch_url);
        let started = Instant::now();
        let fetched = fetch::fetch(&fetch_url, cookie_header.as_deref());
        session.activity.finish(request_id);
        let fetched = match fetched {
            Ok(fetched) => {
                session.record_network(NetworkCall {
                    method: "GET",
                    kind: "document",
                    url: &fetched.url,
                    started,
                    status: fetched.status,
                    bytes: fetched.body.len() as u64,
                    error: None,
                });
                fetched
            }
            Err(error) => {
                session.record_network(NetworkCall {
                    method: "GET",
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
        if let Some(filename) = fetch::attachment_filename(&fetched.headers, &final_url) {
            for header in &fetched.set_cookies {
                session.state.cookies.apply_set_cookie(header, &final_url);
            }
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
        for header in &fetched.set_cookies {
            session.state.cookies.apply_set_cookie(header, &final_url);
        }
        if reload {
            session.state.history.reload_commit(&final_url);
        } else {
            session.state.history.push_navigation(&final_url);
        }
        session.url = final_url.clone();
        let worker_request = WorkerRequest::Navigate {
            url: final_url,
            body: fetched.body,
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
                if reload_requested && reload_budget > 0 {
                    reload_budget -= 1;
                    next_url = url;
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
