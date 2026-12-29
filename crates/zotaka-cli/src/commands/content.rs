use std::path::Path;

use serde_json::{Map, Value, json};
use zotaka_protocol::verbs;
use zotaka_protocol::{ErrorCode, FindResult, ProtocolError, ReadResult, Request};

use super::{CommandOutput, encode_result, session_client};

pub(super) fn read(
    socket_path: &Path,
    extract: Option<String>,
    session: Option<String>,
) -> Result<CommandOutput, ProtocolError> {
    let params = match extract {
        Some(extract) => json!({ "extract": extract }),
        None => json!({}),
    };
    let (session_id, client) = session_client(socket_path, session)?;
    let response = client.send(&Request::new(verbs::READ, Some(session_id), params))?;
    let result: ReadResult = response.into_result()?;
    let json = encode_result(&result, "read result")?;
    Ok(CommandOutput {
        json,
        human: result.content.trim_end().to_owned(),
    })
}

pub(super) fn find(
    socket_path: &Path,
    query: Option<String>,
    role: Option<String>,
    max: Option<String>,
    context: Option<String>,
    session: Option<String>,
) -> Result<CommandOutput, ProtocolError> {
    let mut params = Map::new();
    if let Some(query) = query {
        params.insert("query".to_owned(), Value::String(query));
    }
    if let Some(role) = role {
        params.insert("role".to_owned(), Value::String(role));
    }
    if let Some(raw_max) = max {
        let max: u32 = raw_max.parse().map_err(|_| {
            ProtocolError::new(ErrorCode::MalformedRequest, "--max requires a number")
        })?;
        params.insert("max".to_owned(), json!(max));
    }
    if let Some(raw_context) = context {
        let context: u32 = raw_context.parse().map_err(|_| {
            ProtocolError::new(ErrorCode::MalformedRequest, "--context requires a number")
        })?;
        params.insert("context".to_owned(), json!(context));
    }
    let (session_id, client) = session_client(socket_path, session)?;
    let response = client.send(&Request::new(
        verbs::FIND,
        Some(session_id),
        Value::Object(params),
    ))?;
    let result: FindResult = response.into_result()?;
    let json = encode_result(&result, "find result")?;
    let human = if result.matches.is_empty() {
        "no matches".to_owned()
    } else {
        let mut lines = Vec::new();
        for found in &result.matches {
            lines.push(found.line.clone());
            for context_line in &found.context {
                lines.push(format!("  {context_line}"));
            }
        }
        if result.truncated {
            lines.push("truncated".to_owned());
        }
        lines.join("\n")
    };
    Ok(CommandOutput { json, human })
}
