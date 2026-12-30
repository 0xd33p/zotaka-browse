use serde_json::{Map, Value, json};
use zotaka_protocol::{Request, verbs};

use super::{Outcome, ToolRequest, error_outcome, finish, require_session};
use crate::tools::validate::{string_arg, u32_arg};

pub(super) fn find(
    request: &ToolRequest<'_>,
    args: &Map<String, Value>,
) -> Result<Outcome, super::Failure> {
    let mut params = Map::new();
    for key in ["query", "role"] {
        if let Some(value) = string_arg(args, key)? {
            params.insert(key.to_owned(), Value::String(value));
        }
    }
    for key in ["max", "context"] {
        if let Some(value) = u32_arg(args, key)? {
            params.insert(key.to_owned(), json!(value));
        }
    }
    let session = match require_session(request) {
        Ok(session) => session,
        Err(error) => return Ok(error_outcome(&error)),
    };
    let protocol = Request::new(verbs::FIND, Some(session), Value::Object(params));
    finish(request, protocol)
}

pub(super) fn find_text(result: &Value) -> String {
    let Some(matches) = result.get("matches").and_then(Value::as_array) else {
        return String::new();
    };
    if matches.is_empty() {
        return "no matches".to_owned();
    }
    let mut lines = Vec::new();
    for found in matches {
        if let Some(line) = found.get("line").and_then(Value::as_str) {
            lines.push(line.to_owned());
        }
        if let Some(context) = found.get("context").and_then(Value::as_array) {
            for entry in context {
                if let Some(text) = entry.as_str() {
                    lines.push(format!("  {text}"));
                }
            }
        }
    }
    if result.get("truncated").and_then(Value::as_bool) == Some(true) {
        lines.push("truncated".to_owned());
    }
    lines.join("\n")
}
