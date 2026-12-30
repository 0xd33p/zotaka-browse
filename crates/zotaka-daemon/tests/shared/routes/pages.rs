use super::support::*;

const FIXTURE_HTML: &str = include_str!("../../fixtures/fixture.html");
const STYLED_HTML: &str = include_str!("../../fixtures/styled.html");
const SCREENSHOT_HTML: &str = include_str!("../../fixtures/screenshot.html");
const PIXEL_PNG: &[u8] = include_bytes!("../../fixtures/pixel.png");
const SCREENSHOT_OVERSIZED_HTML: &str = include_str!("../../fixtures/screenshot-oversized.html");
const OVERSIZED_IMAGE_BYTES: usize = 2 * 1024 * 1024 + 1;
const CASCADE_HTML: &str = include_str!("../../fixtures/cascade.html");
const JS_REWRITE_HTML: &str = include_str!("../../fixtures/js-rewrite.html");
const JS_ORDER_HTML: &str = include_str!("../../fixtures/js-order.html");
const JS_ERROR_HTML: &str = include_str!("../../fixtures/js-error.html");
const JS_EXTERNAL_HTML: &str = include_str!("../../fixtures/js-external.html");
const EXTERNAL_SCRIPT_JS: &str = include_str!("../../fixtures/external-script.js");
const JS_BUSY_HTML: &str = include_str!("../../fixtures/js-busy.html");
const JS_HEAP_HTML: &str = include_str!("../../fixtures/js-heap.html");
const JS_TIMER_BUSY_HTML: &str = include_str!("../../fixtures/js-timer-busy.html");
const LAYOUT_HTML: &str = include_str!("../../fixtures/layout.html");
const LAYOUT_ERRORS_HTML: &str = include_str!("../../fixtures/layout-errors.html");
const LAYOUT_RAF_BUSY_HTML: &str = include_str!("../../fixtures/layout-raf-busy.html");
const LAYOUT_RESIZE_BUSY_HTML: &str = include_str!("../../fixtures/layout-resize-busy.html");
const LAYOUT_HEAP_HTML: &str = include_str!("../../fixtures/layout-heap.html");
const ACTIONS_FORM_HTML: &str = include_str!("../../fixtures/actions-form.html");
const ACTIONS_EVENTS_HTML: &str = include_str!("../../fixtures/actions-events.html");
const ACTIONS_BLOCKED_HTML: &str = include_str!("../../fixtures/actions-blocked.html");
const ACTIONS_DELTA_HTML: &str = include_str!("../../fixtures/actions-delta.html");
const ACTIONS_SLOW_HTML: &str = include_str!("../../fixtures/actions-slow.html");
const ACTIONS_POST_HTML: &str = include_str!("../../fixtures/actions-post.html");
const EVENTS_ORDER_HTML: &str = include_str!("../../fixtures/events-order.html");
const EVENTS_ORDER_RESULT_HTML: &str = include_str!("../../fixtures/events-order-result.html");
const WAIT_HTML: &str = include_str!("../../fixtures/wait.html");
const WAIT_NETWORK_HTML: &str = include_str!("../../fixtures/wait-network.html");
const ARTICLE_HTML: &str = include_str!("../../fixtures/article.html");
const FIND_HTML: &str = include_str!("../../fixtures/find.html");
const FRONT_PAGE_HTML: &str = include_str!("../../fixtures/front-page.html");
const TABLE_600_HTML: &str = include_str!("../../fixtures/table-600.html");
const INCOMPLETE_HTML: &str = include_str!("../../fixtures/incomplete.html");
const OBSERVE_HTML: &str = include_str!("../../fixtures/observe.html");
const DIAGNOSTICS_HTML: &str = include_str!("../../fixtures/diagnostics.html");
const CONSOLE_BULK_HTML: &str = include_str!("../../fixtures/console-bulk.html");
const NETWORK_BULK_HTML: &str = include_str!("../../fixtures/network-bulk.html");
const DOWNLOAD_HTML: &str = include_str!("../../fixtures/download.html");

pub fn respond(
    method: &str,
    path: &str,
    query: &str,
    _cookie: &str,
    _headers: &[(String, String)],
    body: &[u8],
) -> Option<RouteResponse> {
    Some(match path {
        "/actions-form.html" => html(ACTIONS_FORM_HTML),
        "/actions-events.html" => html(ACTIONS_EVENTS_HTML),
        "/actions-blocked.html" => html(ACTIONS_BLOCKED_HTML),
        "/actions-delta.html" => html(ACTIONS_DELTA_HTML),
        "/actions-slow.html" => html(ACTIONS_SLOW_HTML),
        "/actions-post.html" => html(ACTIONS_POST_HTML),
        "/events-order.html" => html(EVENTS_ORDER_HTML),
        "/events-order-result.html" => html(EVENTS_ORDER_RESULT_HTML),
        "/actions-result" => {
            let source = if method == "POST" {
                String::from_utf8_lossy(body).into_owned()
            } else {
                query.to_owned()
            };
            html(&actions_result_page(&source))
        }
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
        "/front-page.html" => html(FRONT_PAGE_HTML),
        "/table-600.html" => html(TABLE_600_HTML),
        "/incomplete.html" => html(INCOMPLETE_HTML),
        "/observe.html" => html(OBSERVE_HTML),
        "/diagnostics.html" => html(DIAGNOSTICS_HTML),
        "/console-bulk.html" => html(CONSOLE_BULK_HTML),
        "/network-bulk.html" => html(NETWORK_BULK_HTML),
        "/download.html" => html(DOWNLOAD_HTML),
        "/download" => RouteResponse::Response(FixtureResponse {
            status: "200 OK",
            content_type: "application/octet-stream",
            body: b"download body".to_vec(),
            extra_headers: "Content-Disposition: attachment; filename=\"report.txt\"\r\n"
                .to_owned(),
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
        "/fail" => text("500 Internal Server Error", "text/plain", "boom"),
        "/drop" => RouteResponse::Close,
        _ => return None,
    })
}
