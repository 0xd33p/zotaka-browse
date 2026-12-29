use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    StaleRef,
    Covered,
    Disabled,
    Navigating,
    NotFound,
    Timeout,
    SandboxDenied,
    QuotaExceeded,
    WorkerCrashed,
    Unsupported,
    FetchFailed,
    ParseFailed,
    MalformedJson,
    MalformedRequest,
    UnknownVerb,
    DaemonUnavailable,
    Internal,
}

impl ErrorCode {
    pub fn default_retryable(self) -> bool {
        matches!(
            self,
            Self::Timeout
                | Self::WorkerCrashed
                | Self::DaemonUnavailable
                | Self::QuotaExceeded
        )
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match serde_json::to_value(self) {
            Ok(serde_json::Value::String(name)) => formatter.write_str(&name),
            _ => formatter.write_str("internal"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolError {
    pub code: ErrorCode,
    pub message: String,
    pub retryable: bool,
    pub session: Option<String>,
    pub generation: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after: Option<u64>,
}

impl ProtocolError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            retryable: code.default_retryable(),
            session: None,
            generation: 0,
            retry_after: None,
        }
    }

    pub fn retryable(mut self, retryable: bool) -> Self {
        self.retryable = retryable;
        self
    }

    pub fn retry_after(mut self, seconds: u64) -> Self {
        self.retry_after = Some(seconds);
        self
    }

    pub fn session(mut self, session: impl Into<String>) -> Self {
        self.session = Some(session.into());
        self
    }

    pub fn generation(mut self, generation: u64) -> Self {
        self.generation = generation;
        self
    }

    pub fn with_context(mut self, session: Option<&str>, generation: u64) -> Self {
        if self.session.is_none() {
            self.session = session.map(str::to_owned);
        }
        self.generation = generation;
        self
    }
}
