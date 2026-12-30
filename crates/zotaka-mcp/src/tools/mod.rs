mod execute;
mod schemas;
mod validate;

pub use execute::{Failure, ToolRequest, call};

use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolName {
    Snapshot,
    Act,
    Wait,
    Read,
    Find,
    Screenshot,
}

impl ToolName {
    pub const ALL: [ToolName; 6] = [
        ToolName::Snapshot,
        ToolName::Act,
        ToolName::Wait,
        ToolName::Read,
        ToolName::Screenshot,
        ToolName::Find,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Snapshot => "browser_snapshot",
            Self::Act => "browser_act",
            Self::Wait => "browser_wait",
            Self::Read => "browser_read",
            Self::Find => "browser_find",
            Self::Screenshot => "browser_screenshot",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.name() == name)
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Snapshot => {
                "Capture the current Page as a compact accessibility snapshot with refs, generation, and revision."
            }
            Self::Act => {
                "Run a batch of Actions (click, type, select, check, hover, scroll, key, navigate) in order and return the resulting state, Snapshot delta, settle status, and page errors."
            }
            Self::Wait => {
                "Wait until a Page condition holds and the Page is settled: selector, text, textGone, state, or networkQuiet, with an optional timeout."
            }
            Self::Read => "Read the current Page as ref-free Markdown or visible text.",
            Self::Find => {
                "Search the current Page Snapshot for nodes by text or role and return refs with surrounding context."
            }
            Self::Screenshot => {
                "Rasterize the current Page to a 1280x800 PNG, optionally with numbered annotations mapped to refs."
            }
        }
    }

    pub fn input_schema(self) -> Value {
        schemas::input_schema(self)
    }

    pub fn definition(self) -> Value {
        json!({
            "name": self.name(),
            "description": self.description(),
            "inputSchema": self.input_schema(),
        })
    }
}

pub fn parse_selector(raw: &str) -> Result<Vec<ToolName>, String> {
    let mut selected: Vec<ToolName> = Vec::new();
    for part in raw.split(',') {
        let name = part.trim();
        if name.is_empty() {
            return Err(format!(
                "tool selector entry is empty; valid tools: {}",
                valid_tools()
            ));
        }
        let Some(tool) = ToolName::from_name(name) else {
            return Err(format!(
                "unknown tool in selector: {name}; valid tools: {}",
                valid_tools()
            ));
        };
        if !selected.contains(&tool) {
            selected.push(tool);
        }
    }
    if selected.is_empty() {
        return Err(format!(
            "tool selector is empty; valid tools: {}",
            valid_tools()
        ));
    }
    Ok(ToolName::ALL
        .into_iter()
        .filter(|tool| selected.contains(tool))
        .collect())
}

pub fn definitions(tools: &[ToolName]) -> Vec<Value> {
    tools.iter().map(|tool| tool.definition()).collect()
}

fn valid_tools() -> String {
    ToolName::ALL
        .iter()
        .map(|tool| tool.name())
        .collect::<Vec<_>>()
        .join(", ")
}
