use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageErrorKind {
    Exception,
    SyntaxError,
    Timeout,
    HeapLimit,
    Network,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageError {
    pub kind: PageErrorKind,
    pub message: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub line: Option<u32>,
    #[serde(default)]
    pub column: Option<u32>,
}

impl PageErrorKind {
    pub fn as_name(self) -> &'static str {
        match self {
            Self::Exception => "exception",
            Self::SyntaxError => "syntax_error",
            Self::Timeout => "timeout",
            Self::HeapLimit => "heap_limit",
            Self::Network => "network",
            Self::Unsupported => "unsupported",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "exception" => Some(Self::Exception),
            "syntax_error" => Some(Self::SyntaxError),
            "timeout" => Some(Self::Timeout),
            "heap_limit" => Some(Self::HeapLimit),
            "network" => Some(Self::Network),
            "unsupported" => Some(Self::Unsupported),
            _ => None,
        }
    }
}

impl PageError {
    pub fn new(kind: PageErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            source: None,
            line: None,
            column: None,
        }
    }

    pub fn at(mut self, source: Option<String>, line: Option<u32>, column: Option<u32>) -> Self {
        self.source = source;
        self.line = line;
        self.column = column;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsoleLevel {
    Log,
    Info,
    Warn,
    Error,
    Debug,
}

impl ConsoleLevel {
    pub fn as_name(self) -> &'static str {
        match self {
            Self::Log => "log",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
            Self::Debug => "debug",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsoleMessage {
    pub level: ConsoleLevel,
    pub message: String,
}
