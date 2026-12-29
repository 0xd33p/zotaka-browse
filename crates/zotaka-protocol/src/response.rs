use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::error::{ErrorCode, ProtocolError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Response {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ProtocolError>,
}

impl Response {
    pub fn success<T: Serialize>(result: &T) -> Self {
        match serde_json::to_value(result) {
            Ok(value) => Self {
                ok: true,
                result: Some(value),
                error: None,
            },
            Err(error) => Self::failure(ProtocolError::new(ErrorCode::Internal, error.to_string())),
        }
    }

    pub fn failure(error: ProtocolError) -> Self {
        Self {
            ok: false,
            result: None,
            error: Some(error),
        }
    }

    pub fn into_result<T: DeserializeOwned>(self) -> Result<T, ProtocolError> {
        if self.ok {
            let value = self.result.ok_or_else(|| {
                ProtocolError::new(ErrorCode::Internal, "response is missing result")
            })?;
            serde_json::from_value(value).map_err(|error| {
                ProtocolError::new(ErrorCode::Internal, format!("invalid result: {error}"))
            })
        } else {
            Err(self.error.unwrap_or_else(|| {
                ProtocolError::new(ErrorCode::Internal, "response is missing error")
            }))
        }
    }
}
