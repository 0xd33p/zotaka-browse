use reqwest::header::{HeaderMap, LOCATION};
use url::Url;
use zotaka_protocol::{ErrorCode, ProtocolError};

use super::FetchMethod;

pub(super) fn location(status: u16, headers: &HeaderMap) -> Option<String> {
    if !matches!(status, 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    headers
        .get(LOCATION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

pub(super) fn resolve_location(location: &str, base: &Url) -> Result<Url, ProtocolError> {
    let joined = base.join(location.trim()).map_err(|error| {
        ProtocolError::new(
            ErrorCode::FetchFailed,
            format!("invalid redirect location: {error}"),
        )
    })?;
    let scheme = joined.scheme();
    if !matches!(scheme, "http" | "https") {
        return Err(ProtocolError::new(
            ErrorCode::Unsupported,
            format!("unsupported URL scheme: {scheme}"),
        ));
    }
    Ok(joined)
}

pub(super) fn apply_method(
    status: u16,
    method: &mut FetchMethod,
    body: &mut Option<Vec<u8>>,
    content_type: &mut Option<String>,
) {
    if matches!(status, 301..=303) && *method == FetchMethod::Post {
        *method = FetchMethod::Get;
        *body = None;
        *content_type = None;
    }
}
