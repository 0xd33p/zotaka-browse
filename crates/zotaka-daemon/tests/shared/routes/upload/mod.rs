mod multipart;
mod sha256;

use serde_json::json;

use super::support::*;

const FETCH_POST_HTML: &str = include_str!("../../../fixtures/fetch-post.html");
const FETCH_ERRORS_HTML: &str = include_str!("../../../fixtures/fetch-errors.html");
const FETCH_UPLOAD_HTML: &str = include_str!("../../../fixtures/fetch-upload.html");
const XHR_POST_HTML: &str = include_str!("../../../fixtures/xhr-post.html");
const UPLOAD_HTML: &str = include_str!("../../../fixtures/upload.html");

pub fn respond(
    method: &str,
    path: &str,
    query: &str,
    cookie: &str,
    headers: &[(String, String)],
    body: &[u8],
) -> Option<RouteResponse> {
    Some(match path {
        "/fetch-post.html" => html(FETCH_POST_HTML),
        "/fetch-errors.html" => html(FETCH_ERRORS_HTML),
        "/fetch-upload.html" => html(FETCH_UPLOAD_HTML),
        "/xhr-post.html" => html(XHR_POST_HTML),
        "/upload.html" => html(UPLOAD_HTML),
        "/post-echo" => post_echo(method, query, cookie, headers, body),
        "/fetch-set-cookie" => RouteResponse::Response(FixtureResponse {
            status: "200 OK",
            content_type: "application/json; charset=utf-8",
            body: b"{\"set\":true}".to_vec(),
            extra_headers: "Set-Cookie: fetchsid=fetch-cookie; Path=/\r\n".to_owned(),
        }),
        "/upload" if method == "POST" => upload_response(query, headers, body),
        "/upload" => html(UPLOAD_HTML),
        _ => return None,
    })
}

fn post_echo(
    method: &str,
    query: &str,
    cookie: &str,
    headers: &[(String, String)],
    body: &[u8],
) -> RouteResponse {
    let content_type = header_value(headers, "content-type").unwrap_or("");
    let payload = json!({
        "method": method,
        "tag": query,
        "contentType": content_type,
        "body": String::from_utf8_lossy(body),
        "cookie": cookie,
    });
    let extra_headers = if query.contains("tag=xhr") {
        "Set-Cookie: xhrsid=xhr-cookie; Path=/\r\n".to_owned()
    } else {
        String::new()
    };
    RouteResponse::Response(FixtureResponse {
        status: "200 OK",
        content_type: "application/json; charset=utf-8",
        body: payload.to_string().into_bytes(),
        extra_headers,
    })
}

fn upload_response(query: &str, headers: &[(String, String)], body: &[u8]) -> RouteResponse {
    if query.split('&').any(|part| part == "format=json") {
        match multipart::upload_json(headers, body) {
            Some(value) => json(&value.to_string()),
            None => text("400 Bad Request", "text/plain", "invalid multipart body"),
        }
    } else {
        match multipart::upload_html(headers, body) {
            Some(page) => html(&page),
            None => text("400 Bad Request", "text/plain", "invalid multipart body"),
        }
    }
}
