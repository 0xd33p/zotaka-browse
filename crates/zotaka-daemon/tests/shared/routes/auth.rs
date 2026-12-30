use super::support::*;

const LOGIN_HTML: &str = include_str!("../../fixtures/login.html");
const REDIRECT_MATRIX_HTML: &str = include_str!("../../fixtures/redirect-matrix.html");
const SAMESITE_POST_HTML: &str = include_str!("../../fixtures/samesite-post.html");

const LOGIN_CSRF: &str = "csrf-token-123";
const SESSION_COOKIE: &str = "session=ada-session";

pub fn respond(
    method: &str,
    path: &str,
    query: &str,
    cookie: &str,
    _headers: &[(String, String)],
    body: &[u8],
) -> Option<RouteResponse> {
    Some(match path {
        "/login.html" => html(LOGIN_HTML),
        "/redirect-matrix.html" => html(REDIRECT_MATRIX_HTML),
        "/samesite-post.html" => html(SAMESITE_POST_HTML),
        "/secure-set" => secure_set(),
        "/protected.html" => protected(cookie),
        "/login" if method == "POST" => login_post(body),
        "/login" => html(LOGIN_HTML),
        "/account" => account(cookie),
        "/redirect/301" => redirect("301 Moved Permanently", "/echo-request?status=301"),
        "/redirect/302" => redirect("302 Found", "/echo-request?status=302"),
        "/redirect/303" => redirect("303 See Other", "/echo-request?status=303"),
        "/redirect/307" => redirect("307 Temporary Redirect", "/echo-request?status=307"),
        "/redirect/308" => redirect("308 Permanent Redirect", "/echo-request?status=308"),
        "/hop/first" => hop("302 Found", "/hop/second", "hop1=one; Path=/\r\n"),
        "/hop/fail" => hop("302 Found", "/drop", "hopfail=1; Path=/\r\n"),
        "/hop/second" => hop(
            "303 See Other",
            "/echo-request?status=303",
            "hop2=two; Path=/\r\n",
        ),
        "/echo-request" | "/echo-post-cookie" => echo(method, query, cookie, body),
        _ => return None,
    })
}

fn login_post(body: &[u8]) -> RouteResponse {
    let body_text = String::from_utf8_lossy(body);
    let csrf = form_value(&body_text, "csrf_token");
    let username = form_value(&body_text, "username");
    let password = form_value(&body_text, "password");
    if csrf.as_deref() != Some(LOGIN_CSRF) {
        return login_error("Invalid CSRF token");
    }
    if username.as_deref() == Some("ada") && password.as_deref() == Some("secret") {
        return RouteResponse::Response(FixtureResponse {
            status: "303 See Other",
            content_type: "text/html; charset=utf-8",
            body: b"redirecting".to_vec(),
            extra_headers: format!(
                "Location: /account\r\nSet-Cookie: {SESSION_COOKIE}; Path=/; HttpOnly\r\n"
            ),
        });
    }
    login_error("Invalid username or password")
}

fn login_error(message: &str) -> RouteResponse {
    let page = LOGIN_HTML.replace(
        "<!--login-error-->",
        &format!("<p id=\"login-error\">{}</p>", html_escape(message)),
    );
    html(&page)
}

fn account(cookie: &str) -> RouteResponse {
    if !has_cookie(cookie, SESSION_COOKIE) {
        return RouteResponse::Response(FixtureResponse {
            status: "303 See Other",
            content_type: "text/html; charset=utf-8",
            body: b"redirecting".to_vec(),
            extra_headers: "Location: /login\r\n".to_owned(),
        });
    }
    html(
        "<!DOCTYPE html><html><head><title>Account</title></head><body><h1>Welcome Ada</h1><p>signed in</p><script>localStorage.setItem(\"user\", \"ada\");sessionStorage.setItem(\"last_section\", \"account\");</script></body></html>",
    )
}

fn protected(cookie: &str) -> RouteResponse {
    if !has_cookie(cookie, SESSION_COOKIE) {
        return redirect("303 See Other", "/login");
    }
    html(
        "<!DOCTYPE html><html><head><title>Protected</title></head><body><h1>Protected</h1><script>function line(text){const item=document.createElement(\"p\");item.textContent=text;document.body.appendChild(item);}line(\"user=\"+localStorage.getItem(\"user\"));line(\"old=\"+sessionStorage.getItem(\"last_section\"));</script></body></html>",
    )
}

fn secure_set() -> RouteResponse {
    RouteResponse::Response(FixtureResponse {
        status: "200 OK",
        content_type: "text/html; charset=utf-8",
        body: b"<!DOCTYPE html><html><head><title>Secure Set</title></head><body><h1>Secure Set</h1><script>const out=document.createElement(\"p\");out.textContent=\"doc=\"+document.cookie;document.body.appendChild(out);</script></body></html>".to_vec(),
        extra_headers: "Set-Cookie: secure=1; Path=/; Secure\r\nSet-Cookie: __Host-host=1; Path=/; Secure\r\nSet-Cookie: __Host-nopath=1; Secure\r\nSet-Cookie: __Secure-sec=1; Path=/; Secure\r\nSet-Cookie: __Host-badpath=1; Path=/admin; Secure\r\nSet-Cookie: __Host-baddomain=1; Path=/; Secure; Domain=localhost\r\nSet-Cookie: __Secure-nosecure=1; Path=/\r\nSet-Cookie: secret=hidden; Path=/; HttpOnly\r\n"
            .to_owned(),
    })
}

fn redirect(status: &'static str, location: &str) -> RouteResponse {
    RouteResponse::Response(FixtureResponse {
        status,
        content_type: "text/html; charset=utf-8",
        body: b"redirecting".to_vec(),
        extra_headers: format!("Location: {location}\r\n"),
    })
}

fn hop(status: &'static str, location: &str, set_cookie: &str) -> RouteResponse {
    RouteResponse::Response(FixtureResponse {
        status,
        content_type: "text/html; charset=utf-8",
        body: b"redirecting".to_vec(),
        extra_headers: format!("Location: {location}\r\nSet-Cookie: {set_cookie}"),
    })
}

fn echo(method: &str, query: &str, cookie: &str, body: &[u8]) -> RouteResponse {
    let body_text = String::from_utf8_lossy(body);
    let page = format!(
        "<!DOCTYPE html><html><head><title>Echo Request</title></head><body><h1>Echo Request</h1><p>method={}</p><p>query={}</p><p>body={}</p><p>cookie={}</p></body></html>",
        html_escape(method),
        html_escape(query),
        html_escape(&body_text),
        html_escape(cookie),
    );
    text("200 OK", "text/html; charset=utf-8", &page)
}

fn has_cookie(cookie: &str, expected: &str) -> bool {
    cookie.split(';').any(|part| part.trim() == expected)
}

fn form_value(body: &str, name: &str) -> Option<String> {
    body.split('&')
        .filter(|pair| !pair.is_empty())
        .find_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (percent_decode(key) == name).then(|| percent_decode(value))
        })
}
