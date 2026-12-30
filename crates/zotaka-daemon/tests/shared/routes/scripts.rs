use super::support::*;

const ESM_SPA_HTML: &str = include_str!("../../fixtures/esm-spa.html");
const ESM_APP_JS: &str = include_str!("../../fixtures/esm-app.js");
const ESM_DATA_JS: &str = include_str!("../../fixtures/esm-data.js");
const ESM_LIST_JSON: &str = include_str!("../../fixtures/esm-list.json");
const ESM_LIB_JS: &str = include_str!("../../fixtures/esm-lib.js");
const ESM_PKG_UTIL_JS: &str = include_str!("../../fixtures/esm-pkg/util.js");
const ESM_CLASSIC_DYNAMIC_JS: &str = include_str!("../../fixtures/esm-classic-dynamic.js");
const ESM_FEATURES_HTML: &str = include_str!("../../fixtures/esm-features.html");
const ESM_FEATURES_JS: &str = include_str!("../../fixtures/esm-features.js");
const ESM_SCOPES_HTML: &str = include_str!("../../fixtures/esm-scopes.html");
const ESM_SCOPED_APP_JS: &str = include_str!("../../fixtures/scoped/app.js");
const ESM_SCOPED_LIB_JS: &str = include_str!("../../fixtures/esm-scoped-lib.js");
const ESM_BARE_MISSING_HTML: &str = include_str!("../../fixtures/esm-bare-missing.html");
const ESM_MISSING_HTML: &str = include_str!("../../fixtures/esm-missing.html");
const ESM_BAD_IMPORT_HTML: &str = include_str!("../../fixtures/esm-bad-import.html");
const ESM_BAD_IMPORT_JS: &str = include_str!("../../fixtures/esm-bad-import.js");
const ESM_BAD_SYNTAX_HTML: &str = include_str!("../../fixtures/esm-bad-syntax.html");
const ESM_BAD_SYNTAX_JS: &str = include_str!("../../fixtures/esm-bad-syntax.js");
const ESM_SYNTAX_HTML: &str = include_str!("../../fixtures/esm-syntax.html");
const ESM_SYNTAX_JS: &str = include_str!("../../fixtures/esm-syntax.js");
const ESM_THROW_HTML: &str = include_str!("../../fixtures/esm-throw.html");
const ESM_THROW_JS: &str = include_str!("../../fixtures/esm-throw.js");
const ESM_BUSY_HTML: &str = include_str!("../../fixtures/esm-busy.html");
const ESM_TLA_THROW_HTML: &str = include_str!("../../fixtures/esm-tla-throw.html");
const ESM_DYNAMIC_FAIL_HTML: &str = include_str!("../../fixtures/esm-dynamic-fail.html");
const ESM_PROMISE_BUSY_HTML: &str = include_str!("../../fixtures/esm-promise-busy.html");
const ESM_CYCLE_HTML: &str = include_str!("../../fixtures/esm-cycle.html");
const ESM_CYCLE_A_JS: &str = include_str!("../../fixtures/esm-cycle-a.js");
const ESM_CYCLE_B_JS: &str = include_str!("../../fixtures/esm-cycle-b.js");
const ESM_INVALID_IMPORTMAP_HTML: &str = include_str!("../../fixtures/esm-invalid-importmap.html");
const FETCH_DATA_JSON: &str = include_str!("../../fixtures/fetch-data.json");
const FETCH_SUCCESS_HTML: &str = include_str!("../../fixtures/fetch-success.html");
const FETCH_FAILURE_HTML: &str = include_str!("../../fixtures/fetch-failure.html");
const FETCH_ABORT_HTML: &str = include_str!("../../fixtures/fetch-abort.html");
const XHR_HTML: &str = include_str!("../../fixtures/xhr.html");
const UNHANDLED_REJECTION_HTML: &str = include_str!("../../fixtures/unhandled-rejection.html");

pub fn respond(
    _method: &str,
    path: &str,
    _query: &str,
    _cookie: &str,
    _headers: &[(String, String)],
    _body: &[u8],
) -> Option<RouteResponse> {
    Some(match path {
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
        _ => return None,
    })
}
