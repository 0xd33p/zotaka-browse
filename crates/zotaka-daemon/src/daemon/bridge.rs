use zotaka_protocol::{SessionOp, SessionReply};

use crate::fetch;
use crate::session::NetworkActivity;
use crate::state::{SessionState, same_site};
use crate::worker::FetchedSubresource;

pub(super) fn fetch_subresource(
    state: &mut SessionState,
    disk_bytes: &mut u64,
    disk_max_bytes: u64,
    activity: &mut NetworkActivity,
    page_url: &str,
    url: &str,
    headers: &[(String, String)],
) -> Result<FetchedSubresource, String> {
    let same_site = !page_url.is_empty() && same_site(page_url, url);
    let cookie_header = state.cookie_header(url, false, same_site);
    let request_id = activity.begin(url);
    let fetched = fetch::fetch_resource(url, cookie_header.as_deref(), headers);
    activity.finish(request_id);
    let fetched = fetched.map_err(|error| error.message)?;
    let body_len = fetched.body.len() as u64;
    if disk_max_bytes > 0 && disk_bytes.saturating_add(body_len) > disk_max_bytes {
        return Err(format!(
            "session disk quota exceeded on subresource: {} bytes over limit {}",
            disk_bytes.saturating_add(body_len),
            disk_max_bytes
        ));
    }
    *disk_bytes = disk_bytes.saturating_add(body_len);
    for header in &fetched.set_cookies {
        state.cookies.apply_set_cookie(header, &fetched.url);
    }
    Ok(FetchedSubresource {
        url: fetched.url,
        status: fetched.status,
        status_text: fetched.status_text,
        headers: fetched.headers,
        body: fetched.body,
    })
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
