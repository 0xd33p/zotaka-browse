use zotaka_protocol::{ErrorCode, MultipartPart, ProtocolError};

use super::FetchMethod;
use crate::uploads::{UploadRegistry, build_multipart};

pub struct PreparedBody {
    pub bytes: Option<Vec<u8>>,
    pub content_type: Option<String>,
}

pub fn prepare_body(
    method: FetchMethod,
    text: Option<&str>,
    content_type: Option<&str>,
    parts: &[MultipartPart],
    uploads: &UploadRegistry,
    max_bytes: u64,
) -> Result<PreparedBody, ProtocolError> {
    if method == FetchMethod::Get && (text.is_some() || !parts.is_empty()) {
        return Err(ProtocolError::new(
            ErrorCode::Unsupported,
            "GET request cannot have a body",
        ));
    }
    if !parts.is_empty() {
        let built = build_multipart(parts, uploads, max_bytes)?;
        return Ok(PreparedBody {
            bytes: Some(built.body),
            content_type: Some(built.content_type),
        });
    }
    let Some(text) = text else {
        return Ok(PreparedBody {
            bytes: None,
            content_type: content_type.map(str::to_owned),
        });
    };
    if max_bytes > 0 && text.len() as u64 > max_bytes {
        return Err(ProtocolError::new(
            ErrorCode::QuotaExceeded,
            format!("request body exceeds {max_bytes} bytes limit"),
        )
        .retryable(false));
    }
    Ok(PreparedBody {
        bytes: Some(text.as_bytes().to_vec()),
        content_type: content_type.map(str::to_owned),
    })
}
