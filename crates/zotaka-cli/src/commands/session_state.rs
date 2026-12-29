use std::path::Path;

use serde_json::Value;
use zotaka_protocol::verbs;
use zotaka_protocol::{ProtocolError, Request};

use super::{CommandOutput, resolve_session};
use crate::client::Client;
use crate::daemon::ensure_daemon;

pub(super) fn cookies(
    socket_path: &Path,
    session: Option<String>,
) -> Result<CommandOutput, ProtocolError> {
    let session_id = resolve_session(socket_path, session)?;
    ensure_daemon(socket_path)?;
    let client = Client::new(socket_path.to_path_buf());
    let response = client.send(&Request::new(verbs::COOKIES, Some(session_id), Value::Null))?;
    let result: Value = response.into_result()?;
    let entries = result
        .get("cookies")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let human = if entries.is_empty() {
        "no cookies".to_owned()
    } else {
        entries
            .iter()
            .map(format_cookie)
            .collect::<Vec<_>>()
            .join("\n")
    };
    Ok(CommandOutput {
        json: result,
        human,
    })
}

pub(super) fn storage(
    socket_path: &Path,
    session: Option<String>,
) -> Result<CommandOutput, ProtocolError> {
    let session_id = resolve_session(socket_path, session)?;
    ensure_daemon(socket_path)?;
    let client = Client::new(socket_path.to_path_buf());
    let response = client.send(&Request::new(verbs::STORAGE, Some(session_id), Value::Null))?;
    let result: Value = response.into_result()?;
    let human = format_storage(&result);
    Ok(CommandOutput {
        json: result,
        human,
    })
}

fn format_cookie(cookie: &Value) -> String {
    let field = |name: &str| cookie.get(name).cloned().unwrap_or(Value::Null);
    let expires = match field("expires") {
        Value::Number(number) => format!(" expires={number}"),
        _ => String::new(),
    };
    format!(
        "{}={} domain={} path={} sameSite={} httpOnly={} secure={}{}",
        field("name").as_str().unwrap_or(""),
        field("value").as_str().unwrap_or(""),
        field("domain").as_str().unwrap_or(""),
        field("path").as_str().unwrap_or(""),
        field("sameSite").as_str().unwrap_or(""),
        field("httpOnly").as_bool().unwrap_or(false),
        field("secure").as_bool().unwrap_or(false),
        expires,
    )
}

fn format_storage(result: &Value) -> String {
    let mut lines = Vec::new();
    let mut empty = true;
    for (label, key) in [
        ("localStorage", "localStorage"),
        ("sessionStorage", "sessionStorage"),
    ] {
        let Some(origins) = result.get(key).and_then(Value::as_object) else {
            continue;
        };
        if origins.is_empty() {
            continue;
        }
        empty = false;
        lines.push(format!("{label}:"));
        for (origin, entries) in origins {
            lines.push(format!("  {origin}"));
            if let Some(entries) = entries.as_object() {
                for (item, value) in entries {
                    lines.push(format!("    {item}={}", value.as_str().unwrap_or_default()));
                }
            }
        }
    }
    if empty {
        "no storage".to_owned()
    } else {
        lines.join("\n")
    }
}
