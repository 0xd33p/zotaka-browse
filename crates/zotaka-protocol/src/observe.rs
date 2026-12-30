use serde::{Deserialize, Serialize};

use crate::act::{Delta, UploadFileInfo};
use crate::page::ConsoleLevel;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObserveParams {
    #[serde(default)]
    pub since: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionEvent {
    Action {
        revision: u64,
        op: String,
        #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
        reference: Option<String>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        role: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        name: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        url: String,
        ok: bool,
        #[serde(default)]
        status: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        #[serde(rename = "durationMs", default)]
        duration_ms: u64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<UploadFileInfo>,
    },
    Navigation {
        revision: u64,
        url: String,
        title: String,
        generation: u64,
    },
    Console {
        revision: u64,
        id: u64,
        level: ConsoleLevel,
        message: String,
        #[serde(rename = "atMs")]
        at_ms: u64,
    },
    Network {
        revision: u64,
        id: u64,
        url: String,
        method: String,
        kind: String,
        status: u16,
        bytes: u64,
        #[serde(rename = "startedMs")]
        started_ms: u64,
        #[serde(rename = "durationMs")]
        duration_ms: u64,
    },
}

impl SessionEvent {
    pub fn revision(&self) -> u64 {
        match self {
            Self::Action { revision, .. }
            | Self::Navigation { revision, .. }
            | Self::Console { revision, .. }
            | Self::Network { revision, .. } => *revision,
        }
    }

    pub fn set_revision(&mut self, value: u64) {
        match self {
            Self::Action { revision, .. }
            | Self::Navigation { revision, .. }
            | Self::Console { revision, .. }
            | Self::Network { revision, .. } => *revision = value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObserveResult {
    pub session: String,
    pub url: String,
    pub title: String,
    pub generation: u64,
    pub revision: u64,
    pub since: u64,
    pub delta: Delta,
    pub events: Vec<SessionEvent>,
    pub truncated: bool,
}
