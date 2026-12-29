use serde::{Deserialize, Serialize};

use crate::page::{ConsoleMessage, PageError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotResult {
    pub session: String,
    pub url: String,
    pub title: String,
    pub generation: u64,
    #[serde(default)]
    pub revision: u64,
    pub snapshot: String,
    #[serde(default, rename = "pageErrors")]
    pub page_errors: Vec<PageError>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub console: Vec<ConsoleMessage>,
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
