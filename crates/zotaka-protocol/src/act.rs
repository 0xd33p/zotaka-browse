use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::page::PageError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActParams {
    pub ops: Vec<ActionRequest>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionRequest {
    pub op: String,
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default)]
    pub args: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActResult {
    pub session: String,
    pub url: String,
    pub title: String,
    pub generation: u64,
    pub delta: Value,
    pub settled: bool,
    pub pending_requests: Vec<String>,
    pub page_errors: Vec<PageError>,
}
