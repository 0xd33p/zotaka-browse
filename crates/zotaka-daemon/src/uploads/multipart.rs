use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use zotaka_protocol::{ErrorCode, MultipartPart, MultipartValue, ProtocolError};

use super::UploadRegistry;

pub struct BuiltMultipart {
    pub body: Vec<u8>,
    pub content_type: String,
}

pub fn build_multipart(
    parts: &[MultipartPart],
    registry: &UploadRegistry,
    max_bytes: u64,
) -> Result<BuiltMultipart, ProtocolError> {
    let mut boundary = next_boundary();
    loop {
        let built = encode(parts, registry, &boundary, max_bytes)?;
        if count_occurrences(&built.body, boundary.as_bytes()) <= parts.len() + 1 {
            return Ok(built);
        }
        boundary.push('x');
    }
}

fn count_occurrences(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|window| *window == needle)
        .count()
}

fn encode(
    parts: &[MultipartPart],
    registry: &UploadRegistry,
    boundary: &str,
    max_bytes: u64,
) -> Result<BuiltMultipart, ProtocolError> {
    let mut body = Vec::new();
    for part in parts {
        body.extend_from_slice(b"--");
        body.extend_from_slice(boundary.as_bytes());
        body.extend_from_slice(b"\r\n");
        match &part.value {
            MultipartValue::Text(value) => {
                body.extend_from_slice(
                    format!(
                        "Content-Disposition: form-data; name=\"{}\"\r\n\r\n",
                        header_token(&part.name)
                    )
                    .as_bytes(),
                );
                body.extend_from_slice(value.as_bytes());
                body.extend_from_slice(b"\r\n");
            }
            MultipartValue::File { id } => {
                let file = registry.get(*id).ok_or_else(|| {
                    ProtocolError::new(ErrorCode::NotFound, format!("unknown upload file id: {id}"))
                })?;
                let metadata = fs::metadata(&file.path).map_err(|error| {
                    ProtocolError::new(
                        ErrorCode::NotFound,
                        format!(
                            "upload file is no longer accessible ({}): {error}",
                            file.info.name
                        ),
                    )
                })?;
                if !metadata.is_file() {
                    return Err(ProtocolError::new(
                        ErrorCode::Unsupported,
                        format!("upload path is not a regular file: {}", file.info.name),
                    ));
                }
                let bytes = fs::read(&file.path).map_err(|error| {
                    ProtocolError::new(
                        ErrorCode::NotFound,
                        format!("failed to read upload file {}: {error}", file.info.name),
                    )
                })?;
                body.extend_from_slice(
                    format!(
                        "Content-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n",
                        header_token(&part.name),
                        header_token(&file.info.name),
                        header_token(&file.info.content_type),
                    )
                    .as_bytes(),
                );
                body.extend_from_slice(&bytes);
                body.extend_from_slice(b"\r\n");
            }
        }
        check_limit(body.len(), max_bytes)?;
    }
    body.extend_from_slice(b"--");
    body.extend_from_slice(boundary.as_bytes());
    body.extend_from_slice(b"--\r\n");
    check_limit(body.len(), max_bytes)?;
    Ok(BuiltMultipart {
        body,
        content_type: format!("multipart/form-data; boundary={boundary}"),
    })
}

fn check_limit(len: usize, max_bytes: u64) -> Result<(), ProtocolError> {
    if max_bytes > 0 && len as u64 > max_bytes {
        return Err(ProtocolError::new(
            ErrorCode::QuotaExceeded,
            format!("request body exceeds {max_bytes} bytes limit"),
        )
        .retryable(false));
    }
    Ok(())
}

fn header_token(value: &str) -> String {
    value
        .chars()
        .map(|character| match character {
            '\r' | '\n' | '"' => '_',
            other => other,
        })
        .collect()
}

fn next_boundary() -> String {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let sequence = SEQUENCE.fetch_add(1, Ordering::SeqCst);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    format!("----ZotakaBoundary{nanos:x}{sequence:x}")
}
