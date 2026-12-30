use std::time::Instant;

use zotaka_protocol::{MultipartPart, ProtocolError, SessionEvent, SessionOp, SessionReply};

use crate::diagnostics::{Diagnostics, NetworkCall, record_download_entry, record_network_call};
use crate::fetch::{
    self, FetchCookies, FetchMethod, FetchOptions, FetchedResource, attachment_filename,
    prepare_body,
};
use crate::session::NetworkActivity;
use crate::state::SessionState;
use crate::uploads::UploadRegistry;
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

pub(super) struct SubresourceRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub kind: String,
    pub method: FetchMethod,
    pub body: Option<String>,
    pub content_type: Option<String>,
    pub parts: Vec<MultipartPart>,
}

pub(super) fn fetch_subresource(
    ctx: &mut FetchContext<'_>,
    uploads: &UploadRegistry,
    max_request_body_bytes: u64,
    request: SubresourceRequest,
    accept_language: &str,
) -> Result<FetchedSubresource, String> {
    let method = request.method;
    let prepared = match prepare_body(
        method,
        request.body.as_deref(),
        request.content_type.as_deref(),
        &request.parts,
        uploads,
        max_request_body_bytes,
    ) {
        Ok(prepared) => prepared,
        Err(error) => {
            let message = error.message;
            let started = Instant::now();
            record_network_call(
                ctx.diagnostics,
                ctx.pending_events,
                ctx.origin,
                NetworkCall {
                    method: method.as_str(),
                    kind: &request.kind,
                    url: &request.url,
                    started,
                    status: 0,
                    bytes: 0,
                    error: Some(message.clone()),
                },
            );
            return Err(message);
        }
    };
    let cookies = FetchCookies {
        jar: ctx.state.cookies.clone(),
        top_level: false,
        site_source: ctx.page_url.to_owned(),
    };
    let request_id = ctx.activity.begin(&request.url);
    let started = Instant::now();
    let max_body = (request.kind == "image").then_some(fetch::MAX_IMAGE_BYTES);
    let fetched = fetch::fetch_resource(
        &request.url,
        cookies,
        FetchOptions {
            method,
            body: prepared.bytes.as_deref(),
            content_type: prepared.content_type.as_deref(),
            headers: &request.headers,
            accept_language,
            max_body_bytes: max_body,
        },
    );
    ctx.activity.finish(request_id);
    fetched.apply_cookies(&mut ctx.state.cookies);
    finish_subresource_fetch(
        ctx,
        &request.url,
        &request.kind,
        method.as_str(),
        started,
        fetched.resource,
    )
}

pub(super) fn finish_subresource_fetch(
    ctx: &mut FetchContext<'_>,
    url: &str,
    kind: &str,
    method: &str,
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
                    method,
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
                    method,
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
