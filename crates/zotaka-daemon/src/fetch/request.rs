use std::sync::OnceLock;
use std::time::Duration;

use reqwest::blocking::{Client, RequestBuilder};
use reqwest::header::{ACCEPT, ACCEPT_LANGUAGE, CONTENT_TYPE, HeaderName, HeaderValue, USER_AGENT};
use reqwest::redirect::Policy;
use url::Url;
use zotaka_protocol::{ErrorCode, HTML_ACCEPT, ProtocolError, default_user_agent};

use super::{FetchMethod, response};

pub(super) fn parse_url(raw_url: &str) -> Result<Url, ProtocolError> {
    let parsed = Url::parse(raw_url).map_err(|error| {
        ProtocolError::new(ErrorCode::MalformedRequest, format!("invalid URL: {error}"))
    })?;
    let scheme = parsed.scheme();
    if !matches!(scheme, "http" | "https") {
        return Err(ProtocolError::new(
            ErrorCode::Unsupported,
            format!("unsupported URL scheme: {scheme}"),
        ));
    }
    Ok(parsed)
}

pub(super) struct HopRequest<'a> {
    pub url: &'a Url,
    pub method: FetchMethod,
    pub cookie_header: Option<&'a str>,
    pub body: Option<&'a [u8]>,
    pub content_type: Option<&'a str>,
    pub headers: &'a [(String, String)],
    pub accept_language: &'a str,
}

pub(super) fn build(hop: HopRequest<'_>) -> Result<RequestBuilder, ProtocolError> {
    let headers = hop.headers;
    let has_accept = headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("accept"));
    let has_accept_language = headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("accept-language"));
    let has_content_type = headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("content-type"));
    let method = match hop.method {
        FetchMethod::Get => reqwest::Method::GET,
        FetchMethod::Post => reqwest::Method::POST,
    };
    let mut request = client()?.request(method, hop.url.as_str());
    if let Some(cookie_header) = hop.cookie_header {
        request = request.header("Cookie", cookie_header);
    }
    request = request.header(USER_AGENT, default_user_agent());
    if !has_accept {
        request = request.header(ACCEPT, HTML_ACCEPT);
    }
    if !has_accept_language {
        request = request.header(
            ACCEPT_LANGUAGE,
            HeaderValue::from_str(hop.accept_language).map_err(|_| {
                ProtocolError::new(
                    ErrorCode::MalformedRequest,
                    "invalid Accept-Language header value",
                )
            })?,
        );
    }
    if let Some(content_type) = hop.content_type
        && !has_content_type
    {
        request = request.header(
            CONTENT_TYPE,
            HeaderValue::from_str(content_type).map_err(|_| {
                ProtocolError::new(
                    ErrorCode::MalformedRequest,
                    "invalid Content-Type header value",
                )
            })?,
        );
    }
    request = apply_headers(request, headers)?;
    if let Some(body) = hop.body {
        request = request.body(body.to_vec());
    }
    Ok(request)
}

fn apply_headers(
    mut request: RequestBuilder,
    request_headers: &[(String, String)],
) -> Result<RequestBuilder, ProtocolError> {
    for (name, value) in request_headers {
        let header_name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| {
            ProtocolError::new(
                ErrorCode::MalformedRequest,
                format!("invalid request header name: {name}"),
            )
        })?;
        let header_value = HeaderValue::from_str(value).map_err(|_| {
            ProtocolError::new(
                ErrorCode::MalformedRequest,
                format!("invalid request header value for {name}"),
            )
        })?;
        request = request.header(header_name, header_value);
    }
    Ok(request)
}

fn client() -> Result<&'static Client, ProtocolError> {
    static CLIENT: OnceLock<Result<Client, String>> = OnceLock::new();
    let client = CLIENT.get_or_init(|| {
        Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(Policy::none())
            .build()
            .map_err(|error| error.to_string())
    });
    client.as_ref().map_err(|message| {
        response::fetch_error(format!("failed to build HTTP client: {message}"), false)
    })
}
