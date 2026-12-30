use serde_json::{Value, json};

use super::ToolName;

pub fn input_schema(tool: ToolName) -> Value {
    match tool {
        ToolName::Snapshot => snapshot_schema(),
        ToolName::Act => act_schema(),
        ToolName::Wait => wait_schema(),
        ToolName::Read => read_schema(),
        ToolName::Find => find_schema(),
        ToolName::Screenshot => screenshot_schema(),
    }
}

fn snapshot_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "interactive": {
                "type": "boolean",
                "description": "Only include interactive elements."
            },
            "visible": {
                "type": "boolean",
                "description": "Only include visible elements."
            },
            "compact": {
                "type": "boolean",
                "description": "Use compact snapshot output."
            },
            "depth": {
                "type": "integer",
                "minimum": 0,
                "description": "Limit snapshot depth."
            },
            "scope": {
                "type": "string",
                "description": "Restrict the snapshot to a ref subtree."
            },
            "geometry": {
                "type": "boolean",
                "description": "Include computed style, layout boxes, and text geometry."
            },
            "maxTokens": {
                "type": "integer",
                "minimum": 1,
                "description": "Snapshot token budget; trims deepest non-interactive content first."
            }
        },
        "additionalProperties": false
    })
}

fn act_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "ops": {
                "type": "array",
                "description": "Ordered Action batch: objects with op, optional ref, and args.",
                "items": {
                    "type": "object",
                    "properties": {
                        "op": { "type": "string" },
                        "ref": { "type": "string" },
                        "args": {}
                    },
                    "required": ["op"],
                    "additionalProperties": false
                }
            }
        },
        "required": ["ops"],
        "additionalProperties": false
    })
}

fn wait_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "selector": {
                "type": "string",
                "description": "Wait for a visible element matching the CSS selector."
            },
            "text": {
                "type": "string",
                "description": "Wait for collapsed visible text to appear."
            },
            "textGone": {
                "type": "string",
                "description": "Wait for collapsed visible text to disappear."
            },
            "state": {
                "type": "string",
                "description": "Wait for a JavaScript expression to evaluate truthy."
            },
            "networkQuiet": {
                "type": "boolean",
                "description": "Wait for no in-flight requests and the quiet window."
            },
            "timeoutMs": {
                "type": "integer",
                "description": "Timeout in milliseconds."
            }
        },
        "additionalProperties": false
    })
}

fn read_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "extract": {
                "type": "string",
                "enum": ["markdown", "text"],
                "description": "Extraction format."
            }
        },
        "additionalProperties": false
    })
}

fn find_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "query": {
                "type": "string",
                "description": "Case-insensitive text matched against node roles and accessible names."
            },
            "role": {
                "type": "string",
                "description": "Filter matches to a known Snapshot role."
            },
            "max": {
                "type": "integer",
                "minimum": 1,
                "maximum": 100,
                "description": "Maximum matches to return (default 20)."
            },
            "context": {
                "type": "integer",
                "minimum": 0,
                "maximum": 10,
                "description": "Neighboring context lines before and after each match (default 2)."
            }
        },
        "additionalProperties": false
    })
}

fn screenshot_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "annotate": {
                "type": "boolean",
                "description": "Overlay numbered labels mapped to refs."
            }
        },
        "additionalProperties": false
    })
}
