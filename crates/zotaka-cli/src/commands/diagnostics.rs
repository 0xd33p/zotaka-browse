use std::path::Path;

use serde_json::Value;
use zotaka_protocol::verbs;
use zotaka_protocol::{ConsoleResult, DownloadResult, NetworkResult, ProtocolError, Request};

use super::{CommandOutput, encode_result, session_client};

pub(super) fn console(
    socket_path: &Path,
    session: Option<String>,
) -> Result<CommandOutput, ProtocolError> {
    let (session_id, client) = session_client(socket_path, session)?;
    let response = client.send(&Request::new(verbs::CONSOLE, Some(session_id), Value::Null))?;
    let result: ConsoleResult = response.into_result()?;
    let json = encode_result(&result, "console result")?;
    let human = if result.messages.is_empty() {
        "no console messages".to_owned()
    } else {
        result
            .messages
            .iter()
            .map(|entry| {
                format!(
                    "#{} {} {} ({}ms)",
                    entry.id,
                    level_name(entry.level),
                    entry.message,
                    entry.at_ms
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    Ok(CommandOutput { json, human })
}

pub(super) fn network(
    socket_path: &Path,
    session: Option<String>,
) -> Result<CommandOutput, ProtocolError> {
    let (session_id, client) = session_client(socket_path, session)?;
    let response = client.send(&Request::new(verbs::NETWORK, Some(session_id), Value::Null))?;
    let result: NetworkResult = response.into_result()?;
    let json = encode_result(&result, "network result")?;
    let human = if result.requests.is_empty() {
        "no network requests".to_owned()
    } else {
        result
            .requests
            .iter()
            .map(|request| {
                let error = request
                    .error
                    .as_ref()
                    .map(|error| format!(" error={error}"))
                    .unwrap_or_default();
                format!(
                    "#{} {} {} {} status={} bytes={} started={}ms duration={}ms{}",
                    request.id,
                    request.method,
                    request.url,
                    request.kind,
                    request.status,
                    request.bytes,
                    request.started_ms,
                    request.duration_ms,
                    error
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    Ok(CommandOutput { json, human })
}

pub(super) fn download(
    socket_path: &Path,
    session: Option<String>,
) -> Result<CommandOutput, ProtocolError> {
    let (session_id, client) = session_client(socket_path, session)?;
    let response = client.send(&Request::new(
        verbs::DOWNLOAD,
        Some(session_id),
        Value::Null,
    ))?;
    let result: DownloadResult = response.into_result()?;
    let json = encode_result(&result, "download result")?;
    let human = if result.downloads.is_empty() {
        "no downloads".to_owned()
    } else {
        result
            .downloads
            .iter()
            .map(|download| {
                format!(
                    "#{} {} {} status={} bytes={} started={}ms duration={}ms",
                    download.id,
                    download.filename,
                    download.url,
                    download.status,
                    download.bytes,
                    download.started_ms,
                    download.duration_ms
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    Ok(CommandOutput { json, human })
}

fn level_name(level: zotaka_protocol::ConsoleLevel) -> &'static str {
    match level {
        zotaka_protocol::ConsoleLevel::Log => "log",
        zotaka_protocol::ConsoleLevel::Info => "info",
        zotaka_protocol::ConsoleLevel::Warn => "warn",
        zotaka_protocol::ConsoleLevel::Error => "error",
        zotaka_protocol::ConsoleLevel::Debug => "debug",
    }
}
