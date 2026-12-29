use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use zotaka_protocol::socket::resolve_socket_path;
use zotaka_protocol::verbs;
use zotaka_protocol::{ActResult, ErrorCode, ProtocolError, Request, SnapshotResult};

use crate::args::{Command, Invocation};
use crate::client::Client;
use crate::daemon::ensure_daemon;
use crate::session_file::{read_last_session, write_last_session};

pub struct CommandOutput {
    pub json: Value,
    pub human: String,
}

pub fn execute(invocation: Invocation) -> Result<CommandOutput, ProtocolError> {
    let socket_path = resolve_socket_path(invocation.options.socket);
    match invocation.command {
        Command::Open { url, session } => open(&socket_path, &url, session),
        Command::Snapshot { session } => snapshot(&socket_path, session),
        Command::Act { ops, session } => act(&socket_path, &ops, session),
        Command::Cookies { session } => cookies(&socket_path, session),
        Command::Storage { session } => storage(&socket_path, session),
        Command::DaemonStop => stop(&socket_path),
    }
}

fn open(
    socket_path: &Path,
    url: &str,
    session: Option<String>,
) -> Result<CommandOutput, ProtocolError> {
    ensure_daemon(socket_path)?;
    let client = Client::new(socket_path.to_path_buf());
    let params = json!({
        "ops": [
            { "op": "navigate", "args": { "url": url } }
        ]
    });
    let response = client.send(&Request::new(verbs::ACT, session, params))?;
    let act: ActResult = response.into_result()?;
    write_last_session(socket_path, &act.session);
    snapshot_with_client(&client, act.session)
}

fn snapshot(socket_path: &Path, session: Option<String>) -> Result<CommandOutput, ProtocolError> {
    let session_id = resolve_session(socket_path, session)?;
    ensure_daemon(socket_path)?;
    let client = Client::new(socket_path.to_path_buf());
    snapshot_with_client(&client, session_id)
}

fn act(
    socket_path: &Path,
    ops: &str,
    session: Option<String>,
) -> Result<CommandOutput, ProtocolError> {
    let parsed: Value = serde_json::from_str(ops).map_err(|error| {
        ProtocolError::new(
            ErrorCode::MalformedJson,
            format!("invalid act JSON: {error}"),
        )
    })?;
    let params = match parsed {
        Value::Array(_) => json!({ "ops": parsed }),
        Value::Object(ref object) if object.contains_key("ops") => parsed,
        _ => {
            return Err(ProtocolError::new(
                ErrorCode::MalformedRequest,
                "act JSON must be an array of actions or an object with ops",
            ));
        }
    };
    ensure_daemon(socket_path)?;
    let session_id = match session {
        Some(id) => Some(id),
        None => read_last_session(socket_path),
    };
    let client = Client::new(socket_path.to_path_buf());
    let response = client.send(&Request::new(verbs::ACT, session_id, params))?;
    let result: ActResult = response.into_result()?;
    write_last_session(socket_path, &result.session);
    let json = serde_json::to_value(&result).map_err(|error| {
        ProtocolError::new(
            ErrorCode::Internal,
            format!("failed to encode act result: {error}"),
        )
    })?;
    Ok(CommandOutput {
        json,
        human: format_act(&result),
    })
}

fn format_act(result: &ActResult) -> String {
    let mut lines = vec![
        format!("url: {}", result.url),
        format!("title: {}", result.title),
        format!(
            "generation: {} revision: {}",
            result.generation, result.revision
        ),
        format!(
            "settled: {} pendingRequests: {} pageErrors: {}",
            result.settled,
            result.pending_requests.len(),
            result.page_errors.len()
        ),
        format!(
            "delta: +{} -{} ~{}{}",
            result.delta.added.len(),
            result.delta.removed.len(),
            result.delta.changed.len(),
            if result.delta.truncated {
                " truncated"
            } else {
                ""
            }
        ),
    ];
    for line in &result.delta.added {
        lines.push(format!("+ {line}"));
    }
    for line in &result.delta.removed {
        lines.push(format!("- {line}"));
    }
    for change in &result.delta.changed {
        lines.push(format!(
            "~ {}: {} -> {}",
            change.reference, change.before, change.after
        ));
    }
    for error in &result.page_errors {
        lines.push(format!(
            "pageError: {}: {}",
            error.kind.as_name(),
            error.message
        ));
    }
    lines.join("\n")
}

fn cookies(socket_path: &Path, session: Option<String>) -> Result<CommandOutput, ProtocolError> {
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

fn storage(socket_path: &Path, session: Option<String>) -> Result<CommandOutput, ProtocolError> {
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

fn resolve_session(socket_path: &Path, session: Option<String>) -> Result<String, ProtocolError> {
    match session {
        Some(session) => Ok(session),
        None => read_last_session(socket_path).ok_or_else(|| {
            ProtocolError::new(
                ErrorCode::NotFound,
                "no session found; run zotaka open <url> first",
            )
        }),
    }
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

fn snapshot_with_client(
    client: &Client,
    session_id: String,
) -> Result<CommandOutput, ProtocolError> {
    let request = Request::new(verbs::SNAPSHOT, Some(session_id), Value::Null);
    let response = client.send(&request)?;
    let snapshot: SnapshotResult = response.into_result()?;
    let json = serde_json::to_value(&snapshot).map_err(|error| {
        ProtocolError::new(
            ErrorCode::Internal,
            format!("failed to encode snapshot: {error}"),
        )
    })?;
    Ok(CommandOutput {
        json,
        human: snapshot.snapshot,
    })
}

fn stop(socket_path: &Path) -> Result<CommandOutput, ProtocolError> {
    if !Client::reachable(socket_path) {
        return Ok(CommandOutput {
            json: json!({ "stopped": false }),
            human: "daemon is not running".to_owned(),
        });
    }
    let client = Client::new(socket_path.to_path_buf());
    let response = client.send(&Request::bare(verbs::DAEMON_STOP))?;
    let result: Value = response.into_result()?;
    wait_for_shutdown(socket_path)?;
    Ok(CommandOutput {
        json: result,
        human: "daemon stopped".to_owned(),
    })
}

fn wait_for_shutdown(socket_path: &Path) -> Result<(), ProtocolError> {
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if !socket_path.exists() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err(ProtocolError::new(
        ErrorCode::DaemonUnavailable,
        "daemon did not stop in time",
    ))
}
