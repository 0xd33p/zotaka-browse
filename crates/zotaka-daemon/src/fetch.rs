use std::io::{ErrorKind, Read};
use std::sync::OnceLock;
use std::time::Duration;

use reqwest::blocking::{Client, Response};
use reqwest::redirect::Policy;
use url::Url;
use zotaka_protocol::{ErrorCode, ProtocolError};

pub struct FetchedPage {
    pub url: String,
    pub body: Vec<u8>,
    pub set_cookies: Vec<String>,
}

pub fn fetch(raw_url: &str, cookie_header: Option<&str>) -> Result<FetchedPage, ProtocolError> {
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
    let mut request = client()?.get(parsed.as_str());
    if let Some(cookie_header) = cookie_header {
        request = request.header("Cookie", cookie_header);
    }
    let response = request.send().map_err(map_reqwest_error)?;
    let status = response.status();
    if !status.is_success() {
        let code = status.as_u16();
        let retryable = code >= 500 || matches!(code, 408 | 429);
        return Err(fetch_error(
            format!("fetch failed: http status: {code}"),
            retryable,
        ));
    }
    let final_url = response.url().to_string();
    let set_cookies = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok().map(str::to_owned))
        .collect();
    let body = read_body(response)?;
    Ok(FetchedPage {
        url: final_url,
        body,
        set_cookies,
    })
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

fn read_body(mut response: Response) -> Result<Vec<u8>, ProtocolError> {
    let mut body = Vec::new();
    response.read_to_end(&mut body).map_err(|error| {
        let retryable = matches!(
            error.kind(),
            ErrorKind::TimedOut | ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset
        );
        fetch_error(format!("failed to read response body: {error}"), retryable)
    })?;
    Ok(body)
}

fn map_reqwest_error(error: reqwest::Error) -> ProtocolError {
    let retryable = error.is_timeout() || error.is_connect();
    fetch_error(format!("fetch failed: {error}"), retryable)
}

fn fetch_error(message: String, retryable: bool) -> ProtocolError {
    ProtocolError::new(ErrorCode::FetchFailed, message).retryable(retryable)
}
