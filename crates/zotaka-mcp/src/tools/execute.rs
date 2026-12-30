use std::path::Path;

use serde_json::{Map, Value, json};
use zotaka_protocol::{ErrorCode, ProtocolError, Request, verbs};

use super::ToolName;
use super::validate::{
    argument_object, bool_arg, invalid, reject_unknown, string_arg, u32_arg, u64_arg,
};
use crate::client::Client;
use crate::session;

pub struct ToolRequest<'a> {
    pub tool: ToolName,
    pub arguments: &'a Value,
    pub socket_path: &'a Path,
    pub configured_session: Option<&'a str>,
    pub browser_session: Option<&'a str>,
}

pub struct Outcome {
    pub content: Vec<Value>,
    pub structured_content: Value,
    pub is_error: bool,
}

pub struct Failure {
    pub code: i64,
    pub message: String,
}

impl Failure {
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

pub fn call(request: ToolRequest<'_>) -> Result<Outcome, Failure> {
    let args = argument_object(request.arguments)?;
    reject_unknown(&args, request.tool)?;
    match request.tool {
        ToolName::Snapshot => snapshot(&request, &args),
        ToolName::Act => act(&request, &args),
        ToolName::Wait => wait(&request, &args),
        ToolName::Read => read(&request, &args),
        ToolName::Find => find(&request, &args),
        ToolName::Screenshot => screenshot(&request, &args),
    }
}

fn snapshot(request: &ToolRequest<'_>, args: &Map<String, Value>) -> Result<Outcome, Failure> {
    let mut params = Map::new();
    for key in ["interactive", "visible", "compact", "geometry"] {
        if let Some(value) = bool_arg(args, key)? {
            params.insert(key.to_owned(), Value::Bool(value));
        }
    }
    if let Some(depth) = u32_arg(args, "depth")? {
        params.insert("depth".to_owned(), json!(depth));
    }
    if let Some(scope) = string_arg(args, "scope")? {
        params.insert("scope".to_owned(), Value::String(scope));
    }
    if let Some(max_tokens) = u32_arg(args, "maxTokens")? {
        params.insert("maxTokens".to_owned(), json!(max_tokens));
    }
    let session = match require_session(request) {
        Ok(session) => session,
        Err(error) => return Ok(error_outcome(&error)),
    };
    let protocol = Request::new(verbs::SNAPSHOT, Some(session), Value::Object(params));
    finish(request, protocol)
}

fn act(request: &ToolRequest<'_>, args: &Map<String, Value>) -> Result<Outcome, Failure> {
    let ops = match args.get("ops") {
        Some(Value::Array(ops)) => Value::Array(ops.clone()),
        Some(_) => return Err(invalid("ops must be an array")),
        None => return Err(invalid("missing required argument: ops")),
    };
    let session = session::resolve(
        request.socket_path,
        request.browser_session,
        request.configured_session,
    );
    let protocol = Request::new(verbs::ACT, session, json!({ "ops": ops }));
    finish(request, protocol)
}

fn wait(request: &ToolRequest<'_>, args: &Map<String, Value>) -> Result<Outcome, Failure> {
    let mut condition = Map::new();
    for key in ["selector", "text", "textGone", "state"] {
        if let Some(value) = string_arg(args, key)? {
            condition.insert(key.to_owned(), Value::String(value));
        }
    }
    if let Some(value) = bool_arg(args, "networkQuiet")? {
        condition.insert("networkQuiet".to_owned(), Value::Bool(value));
    }
    let mut params = Map::new();
    params.insert("condition".to_owned(), Value::Object(condition));
    if let Some(timeout_ms) = u64_arg(args, "timeoutMs")? {
        params.insert("timeoutMs".to_owned(), json!(timeout_ms));
    }
    let session = match require_session(request) {
        Ok(session) => session,
        Err(error) => return Ok(error_outcome(&error)),
    };
    let protocol = Request::new(verbs::WAIT, Some(session), Value::Object(params));
    finish(request, protocol)
}

fn read(request: &ToolRequest<'_>, args: &Map<String, Value>) -> Result<Outcome, Failure> {
    let mut params = Map::new();
    if let Some(extract) = string_arg(args, "extract")? {
        if extract != "markdown" && extract != "text" {
            return Err(invalid("extract must be \"markdown\" or \"text\""));
        }
        params.insert("extract".to_owned(), Value::String(extract));
    }
    let session = match require_session(request) {
        Ok(session) => session,
        Err(error) => return Ok(error_outcome(&error)),
    };
    let protocol = Request::new(verbs::READ, Some(session), Value::Object(params));
    finish(request, protocol)
}

fn find(request: &ToolRequest<'_>, args: &Map<String, Value>) -> Result<Outcome, Failure> {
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

fn screenshot(request: &ToolRequest<'_>, args: &Map<String, Value>) -> Result<Outcome, Failure> {
    let annotate = bool_arg(args, "annotate")?.unwrap_or(false);
    let session = match require_session(request) {
        Ok(session) => session,
        Err(error) => return Ok(error_outcome(&error)),
    };
    let protocol = Request::new(
        verbs::SCREENSHOT,
        Some(session),
        json!({ "annotate": annotate }),
    );
    finish(request, protocol)
}

fn require_session(request: &ToolRequest<'_>) -> Result<String, ProtocolError> {
    session::require(
        request.socket_path,
        request.browser_session,
        request.configured_session,
    )
}

fn finish(request: &ToolRequest<'_>, protocol: Request) -> Result<Outcome, Failure> {
    let client = Client::new(request.socket_path);
    match client.call(&protocol) {
        Ok(result) => {
            if request.tool == ToolName::Act
                && let Some(session) = result.get("session").and_then(Value::as_str)
            {
                session::write_last_session(request.socket_path, session);
            }
            Ok(success_outcome(request.tool, result))
        }
        Err(error) => {
            if error.code == ErrorCode::NeedsHuman
                && let Some(session) = error.session.as_deref()
            {
                session::write_last_session(request.socket_path, session);
            }
            Ok(error_outcome(&error))
        }
    }
}

fn success_outcome(tool: ToolName, result: Value) -> Outcome {
    let content = match tool {
        ToolName::Snapshot => vec![text_content(
            result
                .get("snapshot")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        )],
        ToolName::Read => vec![text_content(
            result
                .get("content")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim_end(),
        )],
        ToolName::Find => vec![text_content(&find_text(&result))],
        ToolName::Act | ToolName::Wait => {
            vec![text_content(
                &serde_json::to_string(&result).unwrap_or_default(),
            )]
        }
        ToolName::Screenshot => screenshot_content(&result),
    };
    Outcome {
        content,
        structured_content: result,
        is_error: false,
    }
}

fn find_text(result: &Value) -> String {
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

fn screenshot_content(result: &Value) -> Vec<Value> {
    let data = result
        .get("imageBase64")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let width = result.get("width").and_then(Value::as_u64).unwrap_or(0);
    let height = result.get("height").and_then(Value::as_u64).unwrap_or(0);
    let url = result
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let title = result
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let annotations = result
        .get("annotations")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let summary = format!(
        "screenshot {width}x{height} png of {url} ({title}) with {annotations} annotation(s)"
    );
    vec![
        json!({
            "type": "image",
            "data": data,
            "mimeType": "image/png"
        }),
        text_content(&summary),
    ]
}

fn error_outcome(error: &ProtocolError) -> Outcome {
    let structured_content = serde_json::to_value(error).unwrap_or_else(|_| {
        json!({
            "code": error.code.to_string(),
            "message": error.message,
        })
    });
    Outcome {
        content: vec![text_content(&format!("{}: {}", error.code, error.message))],
        structured_content,
        is_error: true,
    }
}

fn text_content(text: &str) -> Value {
    json!({
        "type": "text",
        "text": text
    })
}
