use std::time::Instant;

use zotaka_protocol::{ProtocolError, SessionEvent, SessionOp, SessionReply};

use crate::diagnostics::{Diagnostics, DownloadDraft, NetworkDraft, elapsed_ms, network_event};
use crate::fetch::{self, FetchedResource, attachment_filename};
use crate::session::NetworkActivity;
use crate::state::{SessionState, same_site};
use crate::worker::FetchedSubresource;

pub(super) struct FetchContext<'a> {
    pub state: &'a mut SessionState,
    pub disk_bytes: &'a mut u64,
    pub disk_max_bytes: u64,
    pub activity: &'a mut NetworkActivity,
    pub diagnostics: &'a mut Diagnostics,
    pub pending_events: &'a mut Vec<SessionEvent>,
    pub page_url: &'a str,
    pub origin: Instant,
}

pub(super) fn fetch_subresource(
    ctx: &mut FetchContext<'_>,
    url: &str,
    headers: &[(String, String)],
    kind: &str,
) -> Result<FetchedSubresource, String> {
    let same_site = !ctx.page_url.is_empty() && same_site(ctx.page_url, url);
    let cookie_header = ctx.state.cookie_header(url, false, same_site);
    let request_id = ctx.activity.begin(url);
    let started = Instant::now();
    let fetched = fetch::fetch_resource(url, cookie_header.as_deref(), headers);
    ctx.activity.finish(request_id);
    finish_subresource_fetch(ctx, url, kind, started, fetched)
}

pub(super) fn finish_subresource_fetch(
    ctx: &mut FetchContext<'_>,
    url: &str,
    kind: &str,
    started: Instant,
    result: Result<FetchedResource, ProtocolError>,
) -> Result<FetchedSubresource, String> {
    let started_ms = elapsed_ms(ctx.origin, started);
    let duration_ms = started.elapsed().as_millis() as u64;
    match result {
        Err(error) => {
            let message = error.message;
            let record = ctx.diagnostics.record_network(NetworkDraft {
                url: url.to_owned(),
                method: "GET".to_owned(),
                kind: kind.to_owned(),
                status: 0,
                bytes: 0,
                started_ms,
                duration_ms,
                error: Some(message.clone()),
            });
            ctx.pending_events.push(network_event(&record));
            Err(message)
        }
        Ok(fetched) => {
            let body_len = fetched.body.len() as u64;
            let record = ctx.diagnostics.record_network(NetworkDraft {
                url: fetched.url.clone(),
                method: "GET".to_owned(),
                kind: kind.to_owned(),
                status: fetched.status,
                bytes: body_len,
                started_ms,
                duration_ms,
                error: None,
            });
            ctx.pending_events.push(network_event(&record));
            if let Some(filename) = attachment_filename(&fetched.headers, &fetched.url) {
                ctx.diagnostics.record_download(DownloadDraft {
                    url: fetched.url.clone(),
                    filename,
                    status: fetched.status,
                    bytes: body_len,
                    started_ms,
                    duration_ms,
                });
            }
            if ctx.disk_max_bytes > 0
                && ctx.disk_bytes.saturating_add(body_len) > ctx.disk_max_bytes
            {
                return Err(format!(
                    "session disk quota exceeded on subresource: {} bytes over limit {}",
                    ctx.disk_bytes.saturating_add(body_len),
                    ctx.disk_max_bytes
                ));
            }
            *ctx.disk_bytes = ctx.disk_bytes.saturating_add(body_len);
            for header in &fetched.set_cookies {
                ctx.state.cookies.apply_set_cookie(header, &fetched.url);
            }
            Ok(FetchedSubresource {
                url: fetched.url,
                status: fetched.status,
                status_text: fetched.status_text,
                headers: fetched.headers,
                body: fetched.body,
            })
        }
    }
}

pub(super) fn apply_session_op(
    state: &mut SessionState,
    page_url: &mut String,
    op: SessionOp,
) -> SessionReply {
    match op {
        SessionOp::HistoryPush { url, state: value } => {
            let reply = state.apply_session_op(SessionOp::HistoryPush {
                url: url.clone(),
                state: value,
            });
            if matches!(reply, SessionReply::Ok) {
                *page_url = url;
            }
            reply
        }
        SessionOp::HistoryReplace { url, state: value } => {
            let reply = state.apply_session_op(SessionOp::HistoryReplace {
                url: url.clone(),
                state: value,
            });
            if matches!(reply, SessionReply::Ok) {
                *page_url = url;
            }
            reply
        }
        SessionOp::HistoryGo { delta } => {
            let reply = state.apply_session_op(SessionOp::HistoryGo { delta });
            if let SessionReply::HistoryMove {
                moved: true, url, ..
            } = &reply
            {
                *page_url = url.clone();
            }
            reply
        }
        other => state.apply_session_op(other),
    }
}
