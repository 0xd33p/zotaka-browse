use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

use serde_json::Value;
use zotaka_protocol::{ErrorCode, ProtocolError, Request, verbs};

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

pub(super) fn state_export(
    socket_path: &Path,
    out: Option<String>,
    session: Option<String>,
) -> Result<CommandOutput, ProtocolError> {
    let session_id = resolve_session(socket_path, session)?;
    ensure_daemon(socket_path)?;
    let client = Client::new(socket_path.to_path_buf());
    let response = client.send(&Request::new(
        verbs::STATE_EXPORT,
        Some(session_id),
        Value::Null,
    ))?;
    let result: Value = response.into_result()?;
    let human = match out {
        Some(path) => {
            let bytes = serde_json::to_vec_pretty(&result).map_err(|error| {
                ProtocolError::new(
                    ErrorCode::Internal,
                    format!("failed to encode state document: {error}"),
                )
            })?;
            write_private(Path::new(&path), &bytes).map_err(|error| {
                ProtocolError::new(
                    ErrorCode::Internal,
                    format!("failed to write state file {path}: {error}"),
                )
            })?;
            format!("wrote {path}")
        }
        None => serde_json::to_string_pretty(&result).map_err(|error| {
            ProtocolError::new(
                ErrorCode::Internal,
                format!("failed to encode state document: {error}"),
            )
        })?,
    };
    Ok(CommandOutput {
        json: result,
        human,
    })
}

pub(super) fn state_import(
    socket_path: &Path,
    path: String,
    session: Option<String>,
) -> Result<CommandOutput, ProtocolError> {
    let bytes = fs::read(&path).map_err(|error| {
        let code = if error.kind() == std::io::ErrorKind::NotFound {
            ErrorCode::NotFound
        } else {
            ErrorCode::Internal
        };
        ProtocolError::new(code, format!("cannot read state file {path}: {error}"))
    })?;
    let document: Value = serde_json::from_slice(&bytes).map_err(|error| {
        ProtocolError::new(
            ErrorCode::MalformedJson,
            format!("invalid state file {path}: {error}"),
        )
    })?;
    let session_id = resolve_session(socket_path, session)?;
    ensure_daemon(socket_path)?;
    let client = Client::new(socket_path.to_path_buf());
    let response = client.send(&Request::new(
        verbs::STATE_IMPORT,
        Some(session_id),
        document,
    ))?;
    let result: Value = response.into_result()?;
    let human = format!(
        "imported {} cookies and {} localStorage origins into {}",
        result["cookies"].as_u64().unwrap_or(0),
        result["local_storage_origins"].as_u64().unwrap_or(0),
        result["session"].as_str().unwrap_or(""),
    );
    Ok(CommandOutput {
        json: result,
        human,
    })
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    file.write_all(bytes)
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
