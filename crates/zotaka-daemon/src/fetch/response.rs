use std::io::{ErrorKind, Read};

use reqwest::blocking::Response;
use url::Url;
use zotaka_protocol::{ErrorCode, ProtocolError};

pub(super) fn set_cookie_headers(response: &Response) -> Vec<String> {
    response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok().map(str::to_owned))
        .collect()
}

pub(super) fn collect_headers(response: &Response) -> Vec<(String, String)> {
    response
        .headers()
        .iter()
        .filter(|(name, _)| !name.as_str().eq_ignore_ascii_case("set-cookie"))
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.as_str().to_owned(), value.to_owned()))
        })
        .collect()
}

pub(super) fn read_body_limited(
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

fn map_body_error(error: std::io::Error) -> ProtocolError {
    let retryable = matches!(
        error.kind(),
        ErrorKind::TimedOut | ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset
    );
    fetch_error(format!("failed to read response body: {error}"), retryable)
}

pub(super) fn map_reqwest_error(error: reqwest::Error) -> ProtocolError {
    let retryable = error.is_timeout() || error.is_connect();
    fetch_error(format!("fetch failed: {error}"), retryable)
}

pub(super) fn fetch_error(message: String, retryable: bool) -> ProtocolError {
    ProtocolError::new(ErrorCode::FetchFailed, message).retryable(retryable)
}
