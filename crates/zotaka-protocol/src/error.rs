use std::fmt;

use serde::{Deserialize, Serialize};

use crate::act::ActResult;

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
    NeedsHuman,
    MalformedJson,
    MalformedRequest,
    UnknownVerb,
    DaemonUnavailable,
    Internal,
}

impl ErrorCode {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "stale_ref" => Some(Self::StaleRef),
            "covered" => Some(Self::Covered),
            "disabled" => Some(Self::Disabled),
            "navigating" => Some(Self::Navigating),
            "not_found" => Some(Self::NotFound),
            "timeout" => Some(Self::Timeout),
            "sandbox_denied" => Some(Self::SandboxDenied),
            "quota_exceeded" => Some(Self::QuotaExceeded),
            "worker_crashed" => Some(Self::WorkerCrashed),
            "unsupported" => Some(Self::Unsupported),
            "fetch_failed" => Some(Self::FetchFailed),
            "parse_failed" => Some(Self::ParseFailed),
            "needs_human" => Some(Self::NeedsHuman),
            "malformed_json" => Some(Self::MalformedJson),
            "malformed_request" => Some(Self::MalformedRequest),
            "unknown_verb" => Some(Self::UnknownVerb),
            "daemon_unavailable" => Some(Self::DaemonUnavailable),
            "internal" => Some(Self::Internal),
            _ => None,
        }
    }

    pub fn default_retryable(self) -> bool {
        matches!(
            self,
            Self::Timeout | Self::WorkerCrashed | Self::DaemonUnavailable | Self::QuotaExceeded
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HumanReason {
    Challenge,
    Takeover,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HumanHelp {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<HumanReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vendor: Option<String>,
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
    #[serde(default, flatten)]
    pub human: Box<HumanHelp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<Box<ActResult>>,
    #[serde(
        default,
        rename = "pendingRequests",
        skip_serializing_if = "Option::is_none"
    )]
    pub pending_requests: Option<Vec<String>>,
}

impl ProtocolError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            retryable: code.default_retryable(),
            session: None,
            generation: 0,
            human: Box::new(HumanHelp::default()),
            retry_after: None,
            state: None,
            pending_requests: None,
        }
    }

    pub fn challenge(mut self, vendor: impl Into<String>) -> Self {
        self.human.reason = Some(HumanReason::Challenge);
        self.human.vendor = Some(vendor.into());
        self
    }

    pub fn human_reason(&self) -> Option<HumanReason> {
        self.human.reason
    }

    pub fn human_vendor(&self) -> Option<&str> {
        self.human.vendor.as_deref()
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

    pub fn state(mut self, state: ActResult) -> Self {
        self.state = Some(Box::new(state));
        self
    }

    pub fn pending_requests(mut self, pending_requests: Vec<String>) -> Self {
        self.pending_requests = Some(pending_requests);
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
