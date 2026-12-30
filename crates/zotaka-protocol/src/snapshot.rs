use serde::{Deserialize, Serialize};

use crate::page::{ConsoleMessage, PageError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Incomplete {
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotResult {
    pub session: String,
    pub url: String,
    pub title: String,
    pub generation: u64,
    #[serde(default)]
    pub revision: u64,
    pub snapshot: String,
    #[serde(default)]
    pub truncated: bool,
    #[serde(default, rename = "estimatedTokens")]
    pub estimated_tokens: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub incomplete: Option<Incomplete>,
    #[serde(default, rename = "pageErrors")]
    pub page_errors: Vec<PageError>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub console: Vec<ConsoleMessage>,
}

pub fn estimate_tokens_bytes(bytes: usize) -> u64 {
    (bytes as u64).div_ceil(4)
}

pub fn estimate_tokens(text: &str) -> u64 {
    estimate_tokens_bytes(text.len())
}

pub const KNOWN_ROLES: &[&str] = &[
    "article",
    "banner",
    "blockquote",
    "button",
    "caption",
    "cell",
    "checkbox",
    "columnheader",
    "combobox",
    "complementary",
    "contentinfo",
    "definition",
    "dialog",
    "figure",
    "form",
    "heading",
    "iframe",
    "img",
    "link",
    "list",
    "listitem",
    "main",
    "navigation",
    "option",
    "paragraph",
    "radio",
    "region",
    "row",
    "searchbox",
    "slider",
    "spinbutton",
    "table",
    "term",
    "textbox",
];

pub fn is_known_role(role: &str) -> bool {
    KNOWN_ROLES.contains(&role)
}
