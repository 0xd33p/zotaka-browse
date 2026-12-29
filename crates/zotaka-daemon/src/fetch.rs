use std::time::Duration;

use ureq::ResponseExt;
use url::Url;
use zotaka_protocol::{ErrorCode, ProtocolError};

pub struct FetchedPage {
    pub url: String,
    pub body: Vec<u8>,
}

pub fn fetch(raw_url: &str) -> Result<FetchedPage, ProtocolError> {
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
    let response = ureq::get(parsed.as_str())
        .config()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .call()
        .map_err(map_ureq_error)?;
    let final_url = response.get_uri().to_string();
    let mut response = response;
    let body = response
        .body_mut()
        .read_to_vec()
        .map_err(|error| fetch_error(format!("failed to read response body: {error}"), true))?;
    Ok(FetchedPage {
        url: final_url,
        body,
    })
}

fn map_ureq_error(error: ureq::Error) -> ProtocolError {
    let retryable = match &error {
        ureq::Error::StatusCode(status) => *status >= 500 || *status == 429 || *status == 408,
        ureq::Error::Timeout(_) => true,
        ureq::Error::Io(_)
        | ureq::Error::ConnectionFailed
        | ureq::Error::HostNotFound
        | ureq::Error::Protocol(_) => true,
        _ => false,
    };
    fetch_error(format!("fetch failed: {error}"), retryable)
}

fn fetch_error(message: String, retryable: bool) -> ProtocolError {
    ProtocolError::new(ErrorCode::FetchFailed, message).retryable(retryable)
}
