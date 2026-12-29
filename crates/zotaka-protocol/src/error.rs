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
    pub fn as_str(self) -> &'static str {
        match self {
            Self::StaleRef => "stale_ref",
            Self::Covered => "covered",
            Self::Disabled => "disabled",
            Self::Navigating => "navigating",
            Self::NotFound => "not_found",
            Self::Timeout => "timeout",
            Self::SandboxDenied => "sandbox_denied",
            Self::QuotaExceeded => "quota_exceeded",
            Self::WorkerCrashed => "worker_crashed",
            Self::Unsupported => "unsupported",
            Self::FetchFailed => "fetch_failed",
            Self::ParseFailed => "parse_failed",
            Self::MalformedJson => "malformed_json",
            Self::MalformedRequest => "malformed_request",
            Self::UnknownVerb => "unknown_verb",
            Self::DaemonUnavailable => "daemon_unavailable",
            Self::Internal => "internal",
        }
    }

    pub fn default_retryable(self) -> bool {
        matches!(
            self,
            Self::Timeout | Self::WorkerCrashed | Self::DaemonUnavailable
        )
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolError {
    pub code: ErrorCode,
    pub message: String,
    pub retryable: bool,
    pub session: Option<String>,
    pub generation: u64,
}

impl ProtocolError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            retryable: code.default_retryable(),
            session: None,
            generation: 0,
        }
    }

    pub fn retryable(mut self, retryable: bool) -> Self {
        self.retryable = retryable;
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
