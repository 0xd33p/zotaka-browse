use serde_json::json;

use super::support::*;

const STATE_HTML: &str = include_str!("../../fixtures/state.html");
const SAMESITE_SAME_HTML: &str = include_str!("../../fixtures/samesite-same.html");
const SAMESITE_CROSS_HTML: &str = include_str!("../../fixtures/samesite-cross.html");
const HISTORY_HTML: &str = include_str!("../../fixtures/history.html");
const HISTORY_ERRORS_HTML: &str = include_str!("../../fixtures/history-errors.html");
const HISTORY_DOC_A_HTML: &str = include_str!("../../fixtures/history-doc-a.html");
const HISTORY_DOC_B_HTML: &str = include_str!("../../fixtures/history-doc-b.html");
const HISTORY_RESET_A_HTML: &str = include_str!("../../fixtures/history-reset-a.html");
const HISTORY_RESET_B_HTML: &str = include_str!("../../fixtures/history-reset-b.html");
const COOKIE_EDGE_HTML: &str = include_str!("../../fixtures/cookie-edge.html");
const STORAGE_HTML: &str = include_str!("../../fixtures/storage.html");
const STORAGE_PROBE_HTML: &str = include_str!("../../fixtures/storage-probe.html");
const STORAGE_READ_HTML: &str = include_str!("../../fixtures/storage-read.html");
const STORAGE_CLEAR_HTML: &str = include_str!("../../fixtures/storage-clear.html");
const STORAGE_QUOTA_HTML: &str = include_str!("../../fixtures/storage-quota.html");
const HUGE_BYTES: usize = 24 * 1024 * 1024;

pub fn respond(
    _method: &str,
    path: &str,
    _query: &str,
    cookie: &str,
    _headers: &[(String, String)],
    _body: &[u8],
) -> Option<RouteResponse> {
    Some(match path {
        "/set-cookie" => RouteResponse::Response(FixtureResponse {
            status: "200 OK",
            content_type: "text/html; charset=utf-8",
            body: b"<html><head><title>Cookie Set</title></head><body><h1>Cookie Set</h1></body></html>"
                .to_vec(),
            extra_headers: "Set-Cookie: sid=alpha; Path=/\r\n".to_owned(),
        }),
        "/echo-cookie" | "/admin/echo-cookie" | "/other/echo-cookie" => {
            let value = if cookie.is_empty() { "none" } else { cookie };
            let body = format!(
                "<html><head><title>Cookie {value}</title></head><body><h1>Cookie {value}</h1></body></html>"
            );
            text("200 OK", "text/html; charset=utf-8", &body)
        }
        "/state.html" => RouteResponse::Response(FixtureResponse {
            status: "200 OK",
            content_type: "text/html; charset=utf-8",
            body: STATE_HTML.as_bytes().to_vec(),
            extra_headers:
                "Set-Cookie: server=cookievalue; Path=/\r\nSet-Cookie: secret=hidden; Path=/; HttpOnly\r\n"
                    .to_owned(),
        }),
        "/samesite-set" => RouteResponse::Response(FixtureResponse {
            status: "200 OK",
            content_type: "text/html; charset=utf-8",
            body: b"<html><head><title>SameSite Set</title></head><body><h1>SameSite Set</h1></body></html>"
                .to_vec(),
            extra_headers: "Set-Cookie: strict=1; Path=/; SameSite=Strict\r\nSet-Cookie: lax=1; Path=/; SameSite=Lax\r\nSet-Cookie: none=1; Path=/; SameSite=None\r\n"
                .to_owned(),
        }),
        "/samesite-same.html" => html(SAMESITE_SAME_HTML),
        "/samesite-cross.html" => html(SAMESITE_CROSS_HTML),
        "/samesite-probe" => {
            let value = if cookie.is_empty() { "none" } else { cookie };
            json(&json!({ "cookie": value }).to_string())
        }
        "/history.html" => html(HISTORY_HTML),
        "/history-errors.html" => html(HISTORY_ERRORS_HTML),
        "/history-doc-a.html" => RouteResponse::Response(FixtureResponse {
            status: "200 OK",
            content_type: "text/html; charset=utf-8",
            body: HISTORY_DOC_A_HTML.as_bytes().to_vec(),
            extra_headers: "Set-Cookie: hist=from-a; Path=/\r\n".to_owned(),
        }),
        "/history-doc-b.html" => RouteResponse::Response(FixtureResponse {
            status: "200 OK",
            content_type: "text/html; charset=utf-8",
            body: HISTORY_DOC_B_HTML.as_bytes().to_vec(),
            extra_headers: "Set-Cookie: histb=from-b; Path=/\r\n".to_owned(),
        }),
        "/history-reset-a.html" => html(HISTORY_RESET_A_HTML),
        "/history-reset-b.html" => html(HISTORY_RESET_B_HTML),
        "/cookie-edge.html" => RouteResponse::Response(FixtureResponse {
            status: "200 OK",
            content_type: "text/html; charset=utf-8",
            body: COOKIE_EDGE_HTML.as_bytes().to_vec(),
            extra_headers: "Set-Cookie: visible=1; Path=/\r\nSet-Cookie: guard=hidden; Path=/; HttpOnly\r\nSet-Cookie: scoped=admin; Path=/admin\r\nSet-Cookie: gone=1; Path=/; Max-Age=0\r\nSet-Cookie: stale=1; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT\r\n"
                .to_owned(),
        }),
        "/storage.html" => html(STORAGE_HTML),
        "/storage-probe.html" => html(STORAGE_PROBE_HTML),
        "/storage-read.html" => html(STORAGE_READ_HTML),
        "/storage-clear.html" => html(STORAGE_CLEAR_HTML),
        "/storage-quota.html" => html(STORAGE_QUOTA_HTML),
        "/huge" => {
            let mut body = String::with_capacity(HUGE_BYTES + 128);
            body.push_str("<html><head><title>Huge</title></head><body><p>");
            body.push_str(&"x".repeat(HUGE_BYTES));
            body.push_str("</p></body></html>");
            text("200 OK", "text/html; charset=utf-8", &body)
        }
        _ => return None,
    })
}
