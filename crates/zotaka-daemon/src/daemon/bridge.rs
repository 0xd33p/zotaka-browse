use std::time::Instant;

use zotaka_protocol::{ProtocolError, SessionEvent, SessionOp, SessionReply};

use crate::diagnostics::{Diagnostics, NetworkCall, record_download_entry, record_network_call};
use crate::fetch::{
    self, FetchCookies, FetchMethod, FetchOptions, FetchedResource, attachment_filename,
};
use crate::session::NetworkActivity;
use crate::state::SessionState;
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
    accept_language: &str,
) -> Result<FetchedSubresource, String> {
    let cookies = FetchCookies {
        jar: ctx.state.cookies.clone(),
        top_level: false,
        site_source: ctx.page_url.to_owned(),
    };
    let request_id = ctx.activity.begin(url);
    let started = Instant::now();
    let max_body = (kind == "image").then_some(fetch::MAX_IMAGE_BYTES);
    let fetched = fetch::fetch_resource(
        url,
        cookies,
        FetchOptions {
            method: FetchMethod::Get,
            body: None,
            content_type: None,
            headers,
            accept_language,
            max_body_bytes: max_body,
        },
    );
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
    match result {
        Err(error) => {
            let message = error.message;
            record_network_call(
                ctx.diagnostics,
                ctx.pending_events,
                ctx.origin,
                NetworkCall {
                    method: "GET",
                    kind,
                    url,
                    started,
                    status: 0,
                    bytes: 0,
                    error: Some(message.clone()),
                },
            );
            Err(message)
        }
        Ok(fetched) => {
            let body_len = fetched.body.len() as u64;
            record_network_call(
                ctx.diagnostics,
                ctx.pending_events,
                ctx.origin,
                NetworkCall {
                    method: "GET",
                    kind,
                    url: &fetched.url,
                    started,
                    status: fetched.status,
                    bytes: body_len,
                    error: None,
                },
            );
            if let Some(filename) = attachment_filename(&fetched.headers, &fetched.url) {
                record_download_entry(
                    ctx.diagnostics,
                    ctx.origin,
                    started,
                    &fetched.url,
                    filename,
                    fetched.status,
                    body_len,
                );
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
            for cookie in &fetched.set_cookies {
                ctx.state
                    .cookies
                    .apply_set_cookie(&cookie.header, &cookie.url);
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
