use std::io::{ErrorKind, Read};
use std::sync::OnceLock;
use std::time::Duration;

use reqwest::blocking::{Client, RequestBuilder, Response};
use reqwest::header::{HeaderName, HeaderValue};
use reqwest::redirect::Policy;
use url::Url;
use zotaka_protocol::{ErrorCode, ProtocolError, sanitize_request_headers};

pub const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;

pub struct FetchedPage {
    pub url: String,
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub set_cookies: Vec<String>,
}

pub struct FetchedResource {
    pub url: String,
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub set_cookies: Vec<String>,
}

pub fn fetch(raw_url: &str, cookie_header: Option<&str>) -> Result<FetchedPage, ProtocolError> {
    let resource = fetch_resource(raw_url, cookie_header, &[])?;
    let status = resource.status;
    if !(200..300).contains(&status) {
        let retryable = status >= 500 || matches!(status, 408 | 429);
        return Err(fetch_error(
            format!("fetch failed: http status: {status}"),
            retryable,
        ));
    }
    Ok(FetchedPage {
        url: resource.url,
        status: resource.status,
        headers: resource.headers,
        body: resource.body,
        set_cookies: resource.set_cookies,
    })
}

pub fn fetch_resource(
    raw_url: &str,
    cookie_header: Option<&str>,
    request_headers: &[(String, String)],
) -> Result<FetchedResource, ProtocolError> {
    fetch_resource_limited(raw_url, cookie_header, request_headers, None)
}

pub fn fetch_resource_limited(
    raw_url: &str,
    cookie_header: Option<&str>,
    request_headers: &[(String, String)],
    max_body_bytes: Option<usize>,
) -> Result<FetchedResource, ProtocolError> {
    let parsed = parse_url(raw_url)?;
    let mut request = client()?.get(parsed.as_str());
    if let Some(cookie_header) = cookie_header {
        request = request.header("Cookie", cookie_header);
    }
    request = apply_headers(request, request_headers)?;
    let response = request.send().map_err(map_reqwest_error)?;
    let status = response.status();
    let status_text = status.canonical_reason().unwrap_or_default().to_owned();
    let final_url = response.url().to_string();
    let set_cookies = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok().map(str::to_owned))
        .collect();
    let headers = response
        .headers()
        .iter()
        .filter(|(name, _)| !name.as_str().eq_ignore_ascii_case("set-cookie"))
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.as_str().to_owned(), value.to_owned()))
        })
        .collect();
    let body = read_body_limited(response, max_body_bytes)?;
    Ok(FetchedResource {
        url: final_url,
        status: status.as_u16(),
        status_text,
        headers,
        body,
        set_cookies,
    })
}

pub fn attachment_filename(headers: &[(String, String)], url: &str) -> Option<String> {
    let value = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-disposition"))
        .map(|(_, value)| value.as_str())?;
    let mut parts = value.split(';');
    let disposition = parts.next()?.trim();
    if !disposition.eq_ignore_ascii_case("attachment") {
        return None;
    }
    let mut filename = None;
    for part in parts {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix("filename*=") {
            let trimmed = rest.trim().trim_matches('"');
            let decoded = trimmed.rsplit('\'').next().unwrap_or(trimmed);
            filename = Some(decoded.to_owned());
        } else if let Some(rest) = part.strip_prefix("filename=") {
            filename = Some(rest.trim().trim_matches('"').to_owned());
        }
    }
    Some(
        filename
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| default_filename(url)),
    )
}

fn default_filename(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|parsed| {
            parsed
                .path_segments()
                .and_then(|mut segments| segments.next_back().map(str::to_owned))
        })
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "download".to_owned())
}

fn parse_url(raw_url: &str) -> Result<Url, ProtocolError> {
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

fn apply_headers(
    mut request: RequestBuilder,
    request_headers: &[(String, String)],
) -> Result<RequestBuilder, ProtocolError> {
    for (name, value) in sanitize_request_headers(request_headers) {
        let header_name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| {
            ProtocolError::new(
                ErrorCode::MalformedRequest,
                format!("invalid request header name: {name}"),
            )
        })?;
        let header_value = HeaderValue::from_str(&value).map_err(|_| {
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
            .redirect(Policy::limited(10))
            .build()
            .map_err(|error| error.to_string())
    });
    client
        .as_ref()
        .map_err(|message| fetch_error(format!("failed to build HTTP client: {message}"), false))
}

fn read_body_limited(
    mut response: Response,
    max_body_bytes: Option<usize>,
) -> Result<Vec<u8>, ProtocolError> {
    let Some(limit) = max_body_bytes else {
        let mut body = Vec::new();
        response.read_to_end(&mut body).map_err(map_body_error)?;
        return Ok(body);
    };
    let mut body = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        let read = response.read(&mut chunk).map_err(map_body_error)?;
        if read == 0 {
            return Ok(body);
        }
        if body.len().saturating_add(read) > limit {
            return Err(fetch_error(
                format!("response body exceeds {limit} bytes limit"),
                false,
            ));
        }
        body.extend_from_slice(&chunk[..read]);
    }
}

fn map_body_error(error: std::io::Error) -> ProtocolError {
    let retryable = matches!(
        error.kind(),
        ErrorKind::TimedOut | ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset
    );
    fetch_error(format!("failed to read response body: {error}"), retryable)
}

fn map_reqwest_error(error: reqwest::Error) -> ProtocolError {
    let retryable = error.is_timeout() || error.is_connect();
    fetch_error(format!("fetch failed: {error}"), retryable)
}

fn fetch_error(message: String, retryable: bool) -> ProtocolError {
    ProtocolError::new(ErrorCode::FetchFailed, message).retryable(retryable)
}
