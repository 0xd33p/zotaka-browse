use serde_json::json;

use super::support::*;

const CHARSET_SCRIPT_HTML: &str = include_str!("../../fixtures/charset-script.html");
const CHARSET_FETCH_HTML: &str = include_str!("../../fixtures/charset-fetch.html");
const FETCH_HEADERS_HTML: &str = include_str!("../../fixtures/fetch-headers.html");

pub fn respond(
    _method: &str,
    path: &str,
    _query: &str,
    cookie: &str,
    headers: &[(String, String)],
    _body: &[u8],
) -> Option<RouteResponse> {
    Some(match path {
        "/charset-windows-1252" => raw(
            "200 OK",
            "text/html; charset=windows-1252",
            b"<html><head><title>Caf\xe9 Windows</title></head><body><h1>Caf\xe9 Windows</h1><p>na\xefve fa\xe7ade</p></body></html>".to_vec(),
        ),
        "/charset-iso-8859-1" => raw(
            "200 OK",
            "text/html; charset=ISO-8859-1",
            b"<html><head><title>Price \x80 5</title></head><body><h1>Price \x80 5</h1><p>Caf\xe9 ISO</p></body></html>".to_vec(),
        ),
        "/charset-utf16le" => raw(
            "200 OK",
            "text/html",
            utf16le_bom("<html><head><title>Caf\u{e9} UTF16</title></head><body><h1>Caf\u{e9} UTF16</h1><p>wide page</p></body></html>"),
        ),
        "/charset-meta" => {
            let mut body = b"<html><head><meta charset=\"windows-1252\"><title>Meta Caf".to_vec();
            body.push(0xE9);
            body.extend_from_slice(b"</title></head><body><h1>Meta Caf");
            body.push(0xE9);
            body.extend_from_slice(b"</h1><p>meta body</p></body></html>");
            raw("200 OK", "text/html", body)
        }
        "/charset-fallback" => {
            let mut body = b"<html><head><title>Fallback Caf".to_vec();
            body.push(0xE9);
            body.extend_from_slice(b"</title></head><body><h1>Fallback Caf");
            body.push(0xE9);
            body.extend_from_slice(b"</h1><p>fallback body</p></body></html>");
            raw("200 OK", "text/html", body)
        }
        "/charset-meta-http-equiv" => {
            let mut body = b"<html><head><meta http-equiv=\"Content-Type\" content=\"text/html; charset=windows-1252\"><title>Equiv Caf".to_vec();
            body.push(0xE9);
            body.extend_from_slice(b"</title></head><body><h1>Equiv Caf");
            body.push(0xE9);
            body.extend_from_slice(b"</h1><p>equiv body</p></body></html>");
            raw("200 OK", "text/html", body)
        }
        "/charset-utf16le-header" => {
            let mut body = utf16le_bom("<html><head><title>Header UTF16</title></head><body><h1>Header UTF16</h1><p>utf16 header</p></body></html>");
            body.drain(..2);
            raw("200 OK", "text/html; charset=utf-16le", body)
        }
        "/charset-script.html" => html(CHARSET_SCRIPT_HTML),
        "/charset-script.js" => {
            let mut body = b"const out = document.getElementById(\"out\"); out.textContent = \"Caf".to_vec();
            body.push(0xE9);
            body.extend_from_slice(b" script\";");
            raw("200 OK", "text/javascript; charset=windows-1252", body)
        }
        "/charset-fetch.html" => html(CHARSET_FETCH_HTML),
        "/charset-text" => {
            let mut body = b"Caf".to_vec();
            body.push(0xE9);
            body.extend_from_slice(b" fetch");
            raw("200 OK", "text/plain; charset=windows-1252", body)
        }
        "/utf8-text" => raw(
            "200 OK",
            "text/plain",
            "Caf\u{e9} utf8".as_bytes().to_vec(),
        ),
        "/fetch-headers.html" => html(FETCH_HEADERS_HTML),
        "/request-headers" => {
            let user_agent = header_value(headers, "user-agent").unwrap_or("");
            let accept = header_value(headers, "accept").unwrap_or("");
            let accept_language = header_value(headers, "accept-language").unwrap_or("");
            let body = format!(
                "<html><head><meta charset=\"utf-8\"><title>Request Headers</title></head><body><h1>Request Headers</h1><p>user-agent={}</p><p>accept={}</p><p>accept-language={}</p></body></html>",
                html_escape(user_agent),
                html_escape(accept),
                html_escape(accept_language)
            );
            text("200 OK", "text/html; charset=utf-8", &body)
        }
        "/challenge/cloudflare" => text(
            "200 OK",
            "text/html; charset=utf-8",
            "<html><head><title>Just a moment...</title></head><body><h1>Checking your browser</h1><div class=\"cf-turnstile\" data-sitekey=\"x\"></div><p>challenges.cloudflare.com</p></body></html>",
        ),
        "/challenge/cloudflare-header" => RouteResponse::Response(FixtureResponse {
            status: "403 Forbidden",
            content_type: "text/html; charset=utf-8",
            body: b"<html><head><title>Blocked</title></head><body><h1>Verification</h1></body></html>".to_vec(),
            extra_headers: "cf-mitigated: challenge\r\n".to_owned(),
        }),
        "/challenge/datadome" => text(
            "403 Forbidden",
            "text/html; charset=utf-8",
            "<html><head><title>DataDome Challenge</title></head><body><h1>Access check</h1><p>captcha-delivery.com datadome</p></body></html>",
        ),
        "/challenge/akamai" => text(
            "403 Forbidden",
            "text/html; charset=utf-8",
            "<html><head><title>Akamai Bot Manager</title></head><body><h1>Please wait</h1><p>bm-verify</p><p>Reference #18.abcdef</p></body></html>",
        ),
        "/challenge/human" => text(
            "403 Forbidden",
            "text/html; charset=utf-8",
            "<html><head><title>HUMAN Verification</title></head><body><h1>Press and hold</h1><div id=\"px-captcha\"></div><p>perimeterx</p></body></html>",
        ),
        "/challenge/recaptcha" => text(
            "429 Too Many Requests",
            "text/html; charset=utf-8",
            "<html><head><title>Verify</title></head><body><h1>Complete the check</h1><div class=\"g-recaptcha\" data-sitekey=\"x\"></div><p>grecaptcha</p></body></html>",
        ),
        "/challenge/recaptcha-sorry" => text(
            "200 OK",
            "text/html; charset=utf-8",
            "<html><head><title>Sorry</title></head><body><h1>Sorry</h1><p>Our systems have detected unusual traffic from your computer network.</p><form action=\"https://www.google.com/sorry/index\"></form></body></html>",
        ),
        "/forbidden" => text("403 Forbidden", "text/plain", "forbidden"),
        "/forbidden-cdn" => text(
            "403 Forbidden",
            "text/html; charset=utf-8",
            "<html><head><title>Forbidden</title></head><body><p>Forbidden by Cloudflare CDN</p></body></html>",
        ),
        "/rate-limited" => text("429 Too Many Requests", "text/plain", "slow down"),
        "/ordinary-cdn" => text(
            "200 OK",
            "text/html; charset=utf-8",
            "<html><head><title>CDN Guide</title></head><body><h1>CDN Guide</h1><p>Cloudflare, Akamai, DataDome, and PerimeterX protect many sites.</p><p>Source may mention _abck, js.datadome.co, client.perimeterx.net, and reCAPTCHA.</p></body></html>",
        ),
        "/ordinary-login" => text(
            "200 OK",
            "text/html; charset=utf-8",
            "<html><head><title>Login</title></head><body><h1>Login</h1><p>Please verify your account while checking your Login details.</p><div class=\"g-recaptcha\" data-sitekey=\"x\"></div><div class=\"cf-turnstile\" data-sitekey=\"y\"></div><!-- <script src=\"https://www.google.com/recaptcha/api.js\"></script> --><!-- <script src=\"https://challenges.cloudflare.com/turnstile/v0/api.js\"></script> --><!-- <script src=\"https://static.cloudflareinsights.com/beacon.min.js\"></script> --></body></html>",
        ),
        "/ordinary-article" => text(
            "200 OK",
            "text/html; charset=utf-8",
            "<html><head><title>Security Article</title></head><body><h1>Security Article</h1><p>Our guide explains unusual traffic, human verification, and access denied errors.</p><p>It covers Cloudflare, Turnstile, DataDome, Akamai, HUMAN, PerimeterX, and reCAPTCHA.</p></body></html>",
        ),
        "/ordinary-cloudflare" => text(
            "200 OK",
            "text/html; charset=utf-8",
            "<html><head><title>Cloudflare Hosted</title></head><body><h1>Cloudflare Hosted</h1><p>Please verify the documentation while checking the guide.</p><!-- <script src=\"https://static.cloudflareinsights.com/beacon.min.js\"></script> --></body></html>",
        ),
        "/ordinary-challenge-prose" => text(
            "200 OK",
            "text/html; charset=utf-8",
            "<html><head><title>Cloudflare challenge and Akamai Bot Manager</title></head><body><h1>Cloudflare challenge and Akamai Bot Manager</h1><p>We cover human challenge trials, edgesuite.net, Reference #18, DataDome Challenge, PerimeterX Challenge, and reCAPTCHA Challenge.</p><pre>Sometimes a site says Just a moment... before it loads.</pre></body></html>",
        ),
        "/echo-headers" => {
            let x_test = header_value(headers, "x-test").unwrap_or("");
            let user_agent = header_value(headers, "user-agent").unwrap_or("");
            let accept = header_value(headers, "accept").unwrap_or("");
            let accept_language = header_value(headers, "accept-language").unwrap_or("");
            let body = json!({
                "xTest": x_test,
                "cookie": cookie,
                "userAgent": user_agent,
                "accept": accept,
                "acceptLanguage": accept_language,
            })
            .to_string();
            RouteResponse::Response(FixtureResponse {
                status: "200 OK",
                content_type: "application/json; charset=utf-8",
                body: body.into_bytes(),
                extra_headers: "X-Echo: yes\r\n".to_owned(),
            })
        }
        "/invalid-utf8" => raw(
            "200 OK",
            "text/html; charset=utf-8",
            b"<html><head><title>Bad \xff byte</title></head><body><p>bad \xfe byte</p></body></html>".to_vec(),
        ),
        _ => return None,
    })
}
