use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub verb: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(default)]
    pub params: Value,
}

impl Request {
    pub fn new(verb: impl Into<String>, session: Option<String>, params: Value) -> Self {
        Self {
            verb: verb.into(),
            session,
            params,
        }
    }

    pub fn bare(verb: impl Into<String>) -> Self {
        Self::new(verb, None, Value::Null)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SnapshotOptions {
    pub interactive: bool,
    pub visible: bool,
    pub compact: bool,
    pub depth: Option<u32>,
    pub scope: Option<String>,
    pub geometry: bool,
    #[serde(rename = "maxTokens")]
    pub max_tokens: Option<u32>,
    pub json: bool,
}

impl Default for SnapshotOptions {
    fn default() -> Self {
        Self {
            interactive: true,
            visible: true,
            compact: true,
            depth: None,
            scope: None,
            geometry: false,
            max_tokens: None,
            json: false,
        }
    }
}
