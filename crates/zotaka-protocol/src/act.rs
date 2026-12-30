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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NavigationMethod {
    Get,
    Post,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigationTarget {
    pub url: String,
    pub method: NavigationMethod,
    pub body: Option<String>,
    pub content_type: Option<String>,
}

impl NavigationTarget {
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            method: NavigationMethod::Get,
            body: None,
            content_type: None,
        }
    }

    pub fn post(
        url: impl Into<String>,
        body: impl Into<String>,
        content_type: impl Into<String>,
    ) -> Self {
        Self {
            url: url.into(),
            method: NavigationMethod::Post,
            body: Some(body.into()),
            content_type: Some(content_type.into()),
        }
    }

    pub fn is_post(&self) -> bool {
        self.method == NavigationMethod::Post
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionTarget {
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeltaChange {
    #[serde(rename = "ref")]
    pub reference: String,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Delta {
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub previous_revision: Option<u64>,
    #[serde(default)]
    pub added: Vec<String>,
    #[serde(default)]
    pub removed: Vec<String>,
    #[serde(default)]
    pub changed: Vec<DeltaChange>,
    #[serde(default)]
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActResult {
    pub session: String,
    pub url: String,
    pub title: String,
    pub generation: u64,
    #[serde(default)]
    pub revision: u64,
    pub delta: Delta,
    pub settled: bool,
    pub pending_requests: Vec<String>,
    pub page_errors: Vec<PageError>,
}
