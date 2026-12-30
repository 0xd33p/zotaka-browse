use serde_json::{Map, Value};

use super::ToolName;
use super::execute::Failure;
use crate::jsonrpc::INVALID_PARAMS;

pub fn argument_object(arguments: &Value) -> Result<Map<String, Value>, Failure> {
    match arguments {
        Value::Null => Ok(Map::new()),
        Value::Object(map) => Ok(map.clone()),
        _ => Err(invalid("arguments must be an object")),
    }
}

pub fn reject_unknown(args: &Map<String, Value>, tool: ToolName) -> Result<(), Failure> {
    let allowed = allowed_keys(tool);
    for key in args.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(invalid(format!("unknown argument: {key}")));
        }
    }
    Ok(())
}

pub fn bool_arg(args: &Map<String, Value>, name: &str) -> Result<Option<bool>, Failure> {
    match args.get(name) {
        None => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        Some(_) => Err(invalid(format!("{name} must be a boolean"))),
    }
}

pub fn string_arg(args: &Map<String, Value>, name: &str) -> Result<Option<String>, Failure> {
    match args.get(name) {
        None => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(invalid(format!("{name} must be a string"))),
    }
}

pub fn u32_arg(args: &Map<String, Value>, name: &str) -> Result<Option<u32>, Failure> {
    match u64_arg(args, name)? {
        None => Ok(None),
        Some(value) => u32::try_from(value)
            .map(Some)
            .map_err(|_| invalid(format!("{name} is out of range"))),
    }
}

pub fn u64_arg(args: &Map<String, Value>, name: &str) -> Result<Option<u64>, Failure> {
    match args.get(name) {
        None => Ok(None),
        Some(Value::Number(number)) => number
            .as_u64()
            .map(Some)
            .ok_or_else(|| invalid(format!("{name} must be a non-negative integer"))),
        Some(_) => Err(invalid(format!("{name} must be a non-negative integer"))),
    }
}

pub fn invalid(detail: impl AsRef<str>) -> Failure {
    Failure::new(
        INVALID_PARAMS,
        format!("Invalid arguments: {}", detail.as_ref()),
    )
}

fn allowed_keys(tool: ToolName) -> &'static [&'static str] {
    match tool {
        ToolName::Snapshot => &["interactive", "visible", "compact", "depth", "scope"],
        ToolName::Act => &["ops"],
        ToolName::Wait => &[
            "selector",
            "text",
            "textGone",
            "state",
            "networkQuiet",
            "timeoutMs",
        ],
        ToolName::Read => &["extract"],
        ToolName::Screenshot => &["annotate"],
    }
}
