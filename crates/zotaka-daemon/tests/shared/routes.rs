use serde_json::json;

const FIXTURE_HTML: &str = include_str!("../fixtures/fixture.html");
const STYLED_HTML: &str = include_str!("../fixtures/styled.html");
const SCREENSHOT_HTML: &str = include_str!("../fixtures/screenshot.html");
const PIXEL_PNG: &[u8] = include_bytes!("../fixtures/pixel.png");
const SCREENSHOT_OVERSIZED_HTML: &str = include_str!("../fixtures/screenshot-oversized.html");
const OVERSIZED_IMAGE_BYTES: usize = 2 * 1024 * 1024 + 1;
const CASCADE_HTML: &str = include_str!("../fixtures/cascade.html");
const JS_REWRITE_HTML: &str = include_str!("../fixtures/js-rewrite.html");
const JS_ORDER_HTML: &str = include_str!("../fixtures/js-order.html");
const JS_ERROR_HTML: &str = include_str!("../fixtures/js-error.html");
const JS_EXTERNAL_HTML: &str = include_str!("../fixtures/js-external.html");
const EXTERNAL_SCRIPT_JS: &str = include_str!("../fixtures/external-script.js");
const JS_BUSY_HTML: &str = include_str!("../fixtures/js-busy.html");
const JS_HEAP_HTML: &str = include_str!("../fixtures/js-heap.html");
const JS_TIMER_BUSY_HTML: &str = include_str!("../fixtures/js-timer-busy.html");
const LAYOUT_HTML: &str = include_str!("../fixtures/layout.html");
const LAYOUT_ERRORS_HTML: &str = include_str!("../fixtures/layout-errors.html");
const LAYOUT_RAF_BUSY_HTML: &str = include_str!("../fixtures/layout-raf-busy.html");
const LAYOUT_RESIZE_BUSY_HTML: &str = include_str!("../fixtures/layout-resize-busy.html");
const LAYOUT_HEAP_HTML: &str = include_str!("../fixtures/layout-heap.html");
const ESM_SPA_HTML: &str = include_str!("../fixtures/esm-spa.html");
const ESM_APP_JS: &str = include_str!("../fixtures/esm-app.js");
const ESM_DATA_JS: &str = include_str!("../fixtures/esm-data.js");
const ESM_LIST_JSON: &str = include_str!("../fixtures/esm-list.json");
const ESM_LIB_JS: &str = include_str!("../fixtures/esm-lib.js");
const ESM_PKG_UTIL_JS: &str = include_str!("../fixtures/esm-pkg/util.js");
const ESM_CLASSIC_DYNAMIC_JS: &str = include_str!("../fixtures/esm-classic-dynamic.js");
const ESM_FEATURES_HTML: &str = include_str!("../fixtures/esm-features.html");
const ESM_FEATURES_JS: &str = include_str!("../fixtures/esm-features.js");
const ESM_SCOPES_HTML: &str = include_str!("../fixtures/esm-scopes.html");
const ESM_SCOPED_APP_JS: &str = include_str!("../fixtures/scoped/app.js");
const ESM_SCOPED_LIB_JS: &str = include_str!("../fixtures/esm-scoped-lib.js");
const ESM_BARE_MISSING_HTML: &str = include_str!("../fixtures/esm-bare-missing.html");
const ESM_MISSING_HTML: &str = include_str!("../fixtures/esm-missing.html");
const ESM_BAD_IMPORT_HTML: &str = include_str!("../fixtures/esm-bad-import.html");
const ESM_BAD_IMPORT_JS: &str = include_str!("../fixtures/esm-bad-import.js");
const ESM_BAD_SYNTAX_HTML: &str = include_str!("../fixtures/esm-bad-syntax.html");
const ESM_BAD_SYNTAX_JS: &str = include_str!("../fixtures/esm-bad-syntax.js");
const ESM_SYNTAX_HTML: &str = include_str!("../fixtures/esm-syntax.html");
const ESM_SYNTAX_JS: &str = include_str!("../fixtures/esm-syntax.js");
const ESM_THROW_HTML: &str = include_str!("../fixtures/esm-throw.html");
const ESM_THROW_JS: &str = include_str!("../fixtures/esm-throw.js");
const ESM_BUSY_HTML: &str = include_str!("../fixtures/esm-busy.html");
const ESM_TLA_THROW_HTML: &str = include_str!("../fixtures/esm-tla-throw.html");
const ESM_DYNAMIC_FAIL_HTML: &str = include_str!("../fixtures/esm-dynamic-fail.html");
const ESM_PROMISE_BUSY_HTML: &str = include_str!("../fixtures/esm-promise-busy.html");
const ESM_CYCLE_HTML: &str = include_str!("../fixtures/esm-cycle.html");
const ESM_CYCLE_A_JS: &str = include_str!("../fixtures/esm-cycle-a.js");
const ESM_CYCLE_B_JS: &str = include_str!("../fixtures/esm-cycle-b.js");
const ESM_INVALID_IMPORTMAP_HTML: &str = include_str!("../fixtures/esm-invalid-importmap.html");
const FETCH_DATA_JSON: &str = include_str!("../fixtures/fetch-data.json");
const FETCH_SUCCESS_HTML: &str = include_str!("../fixtures/fetch-success.html");
const FETCH_FAILURE_HTML: &str = include_str!("../fixtures/fetch-failure.html");
const FETCH_ABORT_HTML: &str = include_str!("../fixtures/fetch-abort.html");
const XHR_HTML: &str = include_str!("../fixtures/xhr.html");
const UNHANDLED_REJECTION_HTML: &str = include_str!("../fixtures/unhandled-rejection.html");
const STATE_HTML: &str = include_str!("../fixtures/state.html");
const SAMESITE_SAME_HTML: &str = include_str!("../fixtures/samesite-same.html");
const SAMESITE_CROSS_HTML: &str = include_str!("../fixtures/samesite-cross.html");
const HISTORY_HTML: &str = include_str!("../fixtures/history.html");
const HISTORY_ERRORS_HTML: &str = include_str!("../fixtures/history-errors.html");
const COOKIE_EDGE_HTML: &str = include_str!("../fixtures/cookie-edge.html");
const STORAGE_HTML: &str = include_str!("../fixtures/storage.html");
const STORAGE_PROBE_HTML: &str = include_str!("../fixtures/storage-probe.html");
const STORAGE_READ_HTML: &str = include_str!("../fixtures/storage-read.html");
const STORAGE_CLEAR_HTML: &str = include_str!("../fixtures/storage-clear.html");
const STORAGE_QUOTA_HTML: &str = include_str!("../fixtures/storage-quota.html");
const ACTIONS_FORM_HTML: &str = include_str!("../fixtures/actions-form.html");
const ACTIONS_EVENTS_HTML: &str = include_str!("../fixtures/actions-events.html");
const ACTIONS_BLOCKED_HTML: &str = include_str!("../fixtures/actions-blocked.html");
const ACTIONS_DELTA_HTML: &str = include_str!("../fixtures/actions-delta.html");
const ACTIONS_SLOW_HTML: &str = include_str!("../fixtures/actions-slow.html");
const ACTIONS_POST_HTML: &str = include_str!("../fixtures/actions-post.html");
const WAIT_HTML: &str = include_str!("../fixtures/wait.html");
const WAIT_NETWORK_HTML: &str = include_str!("../fixtures/wait-network.html");
const ARTICLE_HTML: &str = include_str!("../fixtures/article.html");
const FIND_HTML: &str = include_str!("../fixtures/find.html");
const OBSERVE_HTML: &str = include_str!("../fixtures/observe.html");
const DIAGNOSTICS_HTML: &str = include_str!("../fixtures/diagnostics.html");
const CONSOLE_BULK_HTML: &str = include_str!("../fixtures/console-bulk.html");
const NETWORK_BULK_HTML: &str = include_str!("../fixtures/network-bulk.html");
const DOWNLOAD_HTML: &str = include_str!("../fixtures/download.html");
const HUGE_BYTES: usize = 24 * 1024 * 1024;

pub struct FixtureResponse {
    pub status: &'static str,
    pub content_type: &'static str,
    pub body: Vec<u8>,
    pub extra_headers: String,
}

pub enum RouteResponse {
    Response(FixtureResponse),
    Close,
}

fn text(status: &'static str, content_type: &'static str, body: &str) -> RouteResponse {
    RouteResponse::Response(FixtureResponse {
        status,
        content_type,
        body: body.as_bytes().to_vec(),
        extra_headers: String::new(),
    })
}

fn html(body: &str) -> RouteResponse {
    text("200 OK", "text/html; charset=utf-8", body)
}

fn javascript(body: &str) -> RouteResponse {
    text("200 OK", "text/javascript; charset=utf-8", body)
}

fn json(body: &str) -> RouteResponse {
    RouteResponse::Response(FixtureResponse {
        status: "200 OK",
        content_type: "application/json; charset=utf-8",
        body: body.as_bytes().to_vec(),
        extra_headers: String::new(),
    })
}

fn header_value<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(header, _)| header.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                output.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(value) => {
                        output.push(value);
                        index += 3;
                    }
                    Err(_) => {
                        output.push(bytes[index]);
                        index += 1;
                    }
                }
            }
            byte => {
                output.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&output).into_owned()
}

fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn actions_result_page(query: &str) -> String {
    let mut paragraphs = String::new();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        paragraphs.push_str(&format!(
            "<p>{}={}</p>",
            html_escape(&percent_decode(name)),
            html_escape(&percent_decode(value))
        ));
    }
    format!(
        "<html><head><title>Actions Result</title></head><body><h1>Submitted</h1>{paragraphs}</body></html>"
    )
}

pub fn respond(
    path: &str,
    query: &str,
    cookie: &str,
    headers: &[(String, String)],
) -> RouteResponse {
    match path {
        "/actions-form.html" => html(ACTIONS_FORM_HTML),
        "/actions-events.html" => html(ACTIONS_EVENTS_HTML),
        "/actions-blocked.html" => html(ACTIONS_BLOCKED_HTML),
        "/actions-delta.html" => html(ACTIONS_DELTA_HTML),
        "/actions-slow.html" => html(ACTIONS_SLOW_HTML),
        "/actions-post.html" => html(ACTIONS_POST_HTML),
        "/actions-result" => html(&actions_result_page(query)),
        "/slow" => {
            std::thread::sleep(std::time::Duration::from_millis(150));
            json("{\"done\":true}")
        }
        "/very-slow" => {
            std::thread::sleep(std::time::Duration::from_millis(600));
            json("{\"done\":true}")
        }
        "/wait.html" => html(WAIT_HTML),
        "/wait-network.html" => html(WAIT_NETWORK_HTML),
        "/article.html" => html(ARTICLE_HTML),
        "/find.html" => html(FIND_HTML),
        "/observe.html" => html(OBSERVE_HTML),
        "/diagnostics.html" => html(DIAGNOSTICS_HTML),
        "/console-bulk.html" => html(CONSOLE_BULK_HTML),
        "/network-bulk.html" => html(NETWORK_BULK_HTML),
        "/download.html" => html(DOWNLOAD_HTML),
        "/download" => RouteResponse::Response(FixtureResponse {
            status: "200 OK",
            content_type: "application/octet-stream",
            body: b"download body".to_vec(),
            extra_headers: "Content-Disposition: attachment; filename=\"report.txt\"\r\n".to_owned(),
        }),
        "/" | "/fixture.html" => html(FIXTURE_HTML),
        "/styled.html" => html(STYLED_HTML),
        "/screenshot.html" => html(SCREENSHOT_HTML),
        "/screenshot-oversized.html" => html(SCREENSHOT_OVERSIZED_HTML),
        "/oversized-image.png" => RouteResponse::Response(FixtureResponse {
            status: "200 OK",
            content_type: "image/png",
            body: vec![0u8; OVERSIZED_IMAGE_BYTES],
            extra_headers: String::new(),
        }),
        "/pixel.png" => RouteResponse::Response(FixtureResponse {
            status: "200 OK",
            content_type: "image/png",
            body: PIXEL_PNG.to_vec(),
            extra_headers: String::new(),
        }),
        "/cascade.html" => html(CASCADE_HTML),
        "/js-rewrite.html" => html(JS_REWRITE_HTML),
        "/js-order.html" => html(JS_ORDER_HTML),
        "/js-error.html" => html(JS_ERROR_HTML),
        "/js-external.html" => html(JS_EXTERNAL_HTML),
        "/external-script.js" => javascript(EXTERNAL_SCRIPT_JS),
        "/js-busy.html" => html(JS_BUSY_HTML),
        "/js-heap.html" => html(JS_HEAP_HTML),
        "/js-timer-busy.html" => html(JS_TIMER_BUSY_HTML),
        "/layout.html" => html(LAYOUT_HTML),
        "/layout-errors.html" => html(LAYOUT_ERRORS_HTML),
        "/layout-raf-busy.html" => html(LAYOUT_RAF_BUSY_HTML),
        "/layout-resize-busy.html" => html(LAYOUT_RESIZE_BUSY_HTML),
        "/layout-heap.html" => html(LAYOUT_HEAP_HTML),
        "/esm-spa.html" => html(ESM_SPA_HTML),
        "/esm-app.js" => javascript(ESM_APP_JS),
        "/esm-data.js" => javascript(ESM_DATA_JS),
        "/esm-list.json" => json(ESM_LIST_JSON),
        "/esm-lib.js" => javascript(ESM_LIB_JS),
        "/esm-pkg/util.js" => javascript(ESM_PKG_UTIL_JS),
        "/esm-classic-dynamic.js" => javascript(ESM_CLASSIC_DYNAMIC_JS),
        "/esm-features.html" => html(ESM_FEATURES_HTML),
        "/esm-features.js" => javascript(ESM_FEATURES_JS),
        "/esm-scopes.html" => html(ESM_SCOPES_HTML),
        "/scoped/app.js" => javascript(ESM_SCOPED_APP_JS),
        "/esm-scoped-lib.js" => javascript(ESM_SCOPED_LIB_JS),
        "/esm-bare-missing.html" => html(ESM_BARE_MISSING_HTML),
        "/esm-missing.html" => html(ESM_MISSING_HTML),
        "/esm-bad-import.html" => html(ESM_BAD_IMPORT_HTML),
        "/esm-bad-import.js" => javascript(ESM_BAD_IMPORT_JS),
        "/esm-bad-syntax.html" => html(ESM_BAD_SYNTAX_HTML),
        "/esm-bad-syntax.js" => javascript(ESM_BAD_SYNTAX_JS),
        "/esm-syntax.html" => html(ESM_SYNTAX_HTML),
        "/esm-syntax.js" => javascript(ESM_SYNTAX_JS),
        "/esm-throw.html" => html(ESM_THROW_HTML),
        "/esm-throw.js" => javascript(ESM_THROW_JS),
        "/esm-busy.html" => html(ESM_BUSY_HTML),
        "/esm-tla-throw.html" => html(ESM_TLA_THROW_HTML),
        "/esm-dynamic-fail.html" => html(ESM_DYNAMIC_FAIL_HTML),
        "/esm-promise-busy.html" => html(ESM_PROMISE_BUSY_HTML),
        "/esm-cycle.html" => html(ESM_CYCLE_HTML),
        "/esm-cycle-a.js" => javascript(ESM_CYCLE_A_JS),
        "/esm-cycle-b.js" => javascript(ESM_CYCLE_B_JS),
        "/esm-invalid-importmap.html" => html(ESM_INVALID_IMPORTMAP_HTML),
        "/fetch-data.json" => RouteResponse::Response(FixtureResponse {
            status: "200 OK",
            content_type: "application/json; charset=utf-8",
            body: FETCH_DATA_JSON.as_bytes().to_vec(),
            extra_headers: "X-Fixture: yes\r\n".to_owned(),
        }),
        "/fetch-success.html" => html(FETCH_SUCCESS_HTML),
        "/fetch-failure.html" => html(FETCH_FAILURE_HTML),
        "/fetch-abort.html" => html(FETCH_ABORT_HTML),
        "/xhr.html" => html(XHR_HTML),
        "/unhandled-rejection.html" => html(UNHANDLED_REJECTION_HTML),
        "/echo-headers" => {
            let x_test = header_value(headers, "x-test").unwrap_or("");
            let body = json!({ "xTest": x_test, "cookie": cookie }).to_string();
            RouteResponse::Response(FixtureResponse {
                status: "200 OK",
                content_type: "application/json; charset=utf-8",
                body: body.into_bytes(),
                extra_headers: "X-Echo: yes\r\n".to_owned(),
            })
        }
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
        "/invalid-utf8" => RouteResponse::Response(FixtureResponse {
            status: "200 OK",
            content_type: "text/html; charset=utf-8",
            body: b"\xff\xfe\xfd<html>".to_vec(),
            extra_headers: String::new(),
        }),
        "/fail" => text("500 Internal Server Error", "text/plain", "boom"),
        "/drop" => RouteResponse::Close,
        _ => text("404 Not Found", "text/plain", "missing"),
    }
}
