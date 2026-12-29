use serde::{Deserialize, Serialize};

use crate::page::PageError;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WaitParams {
    #[serde(default)]
    pub condition: WaitCondition,
    #[serde(default)]
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WaitCondition {
    #[serde(default)]
    pub selector: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub text_gone: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub network_quiet: Option<bool>,
}

impl WaitCondition {
    pub fn resolve(&self) -> Result<WaitCheck, String> {
        let mut chosen: Option<WaitCheck> = None;
        let mut set = |candidate: WaitCheck| -> Result<(), String> {
            if chosen.is_some() {
                return Err(
                    "wait condition must name exactly one of selector, text, textGone, state, or networkQuiet"
                        .to_owned(),
                );
            }
            chosen = Some(candidate);
            Ok(())
        };
        if let Some(selector) = &self.selector {
            set(WaitCheck::Selector(require_value("selector", selector)?))?;
        }
        if let Some(text) = &self.text {
            set(WaitCheck::Text(require_value("text", text)?))?;
        }
        if let Some(text_gone) = &self.text_gone {
            set(WaitCheck::TextGone(require_value("textGone", text_gone)?))?;
        }
        if let Some(state) = &self.state {
            set(WaitCheck::State(require_value("state", state)?))?;
        }
        if let Some(network_quiet) = self.network_quiet {
            if !network_quiet {
                return Err("networkQuiet must be true when provided".to_owned());
            }
            set(WaitCheck::NetworkQuiet)?;
        }
        chosen.ok_or_else(|| {
            "wait requires one of selector, text, textGone, state, or networkQuiet".to_owned()
        })
    }
}

fn require_value(name: &str, value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("wait {name} must not be empty"));
    }
    Ok(value.to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WaitCheck {
    Selector(String),
    Text(String),
    TextGone(String),
    State(String),
    NetworkQuiet,
}

impl WaitCheck {
    pub fn describe(&self) -> String {
        match self {
            Self::Selector(selector) => format!("selector {selector}"),
            Self::Text(text) => format!("text {text:?}"),
            Self::TextGone(text) => format!("textGone {text:?}"),
            Self::State(expression) => format!("state {expression:?}"),
            Self::NetworkQuiet => "networkQuiet".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaitResult {
    pub session: String,
    pub url: String,
    pub title: String,
    pub generation: u64,
    #[serde(default)]
    pub revision: u64,
    pub settled: bool,
    pub pending_requests: Vec<String>,
    pub page_errors: Vec<PageError>,
}
