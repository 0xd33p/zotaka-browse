use serde_json::{Map, Value};

use super::Server;
use crate::jsonrpc::INVALID_PARAMS;
use crate::tools::{self, Failure, ToolName, ToolRequest};

pub fn call_tool(
    server: &Server,
    params: &Value,
    browser_session: Option<String>,
) -> Result<Value, Failure> {
    let Some(object) = params.as_object() else {
        return Err(Failure::new(
            INVALID_PARAMS,
            "Invalid params: tools/call requires an object",
        ));
    };
    let Some(name) = object.get("name").and_then(Value::as_str) else {
        return Err(Failure::new(
            INVALID_PARAMS,
            "Invalid params: tools/call requires a string name",
        ));
    };
    let config = server.config();
    let Some(tool) = ToolName::from_name(name).filter(|tool| config.tools.contains(tool)) else {
        return Err(Failure::new(
            INVALID_PARAMS,
            format!("Unknown tool: {name}"),
        ));
    };
    let arguments = match object.get("arguments") {
        None | Some(Value::Null) => Value::Null,
        Some(value @ Value::Object(_)) => value.clone(),
        Some(_) => {
            return Err(Failure::new(
                INVALID_PARAMS,
                "Invalid arguments: arguments must be an object",
            ));
        }
    };
    let request = ToolRequest {
        tool,
        arguments: &arguments,
        socket_path: &config.socket_path,
        configured_session: config.session.as_deref(),
        browser_session: browser_session.as_deref(),
    };
    let outcome = tools::call(request)?;
    let mut result = Map::new();
    result.insert("content".to_owned(), Value::Array(outcome.content));
    result.insert("structuredContent".to_owned(), outcome.structured_content);
    result.insert("isError".to_owned(), Value::Bool(outcome.is_error));
    Ok(Value::Object(result))
}
