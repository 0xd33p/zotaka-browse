mod auth;
mod network;
mod pages;
mod scripts;
mod state;
mod support;
mod upload;

pub use support::RouteResponse;

use support::text;

pub fn respond(
    method: &str,
    path: &str,
    query: &str,
    cookie: &str,
    headers: &[(String, String)],
    body: &[u8],
) -> RouteResponse {
    let routes = [
        pages::respond,
        scripts::respond,
        network::respond,
        state::respond,
        auth::respond,
        upload::respond,
    ];
    for route in routes {
        if let Some(response) = route(method, path, query, cookie, headers, body) {
            return response;
        }
    }
    text("404 Not Found", "text/plain", "missing")
}
