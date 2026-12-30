use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use zotaka_protocol::socket::resolve_socket_path;
use zotaka_protocol::verbs;
use zotaka_protocol::{ActResult, ErrorCode, ProtocolError, Request, SnapshotResult};

use crate::args::{Command, Invocation, SnapshotFlags};
use crate::client::Client;
use crate::daemon::ensure_daemon;
use crate::session_file::{read_last_session, write_last_session};

mod act;
mod diagnostics;
mod read_find;
mod screenshot;
mod session_state;
mod wait_observe;

pub struct CommandOutput {
    pub json: Value,
    pub human: String,
}

pub fn execute(invocation: Invocation) -> Result<CommandOutput, ProtocolError> {
    let socket_path = resolve_socket_path(invocation.options.socket);
    match invocation.command {
        Command::Open { url, session } => open(&socket_path, &url, session),
        Command::Snapshot { session, flags } => snapshot(&socket_path, session, flags),
        Command::Act { ops, session } => act::act(&socket_path, &ops, session),
        Command::Wait {
            selector,
            text,
            text_gone,
            state,
            network_quiet,
            timeout_ms,
            session,
        } => wait_observe::wait(
            &socket_path,
            wait_observe::WaitFlags {
                selector,
                text,
                text_gone,
                state,
                network_quiet,
                timeout_ms,
                session,
            },
        ),
        Command::Observe { since, session } => wait_observe::observe(&socket_path, since, session),
        Command::Read { extract, session } => read_find::read(&socket_path, extract, session),
        Command::Find {
            query,
            role,
            max,
            context,
            session,
        } => read_find::find(&socket_path, query, role, max, context, session),
        Command::Screenshot {
            annotate,
            out,
            session,
        } => screenshot::screenshot(&socket_path, annotate, out, session),
        Command::Console { session } => diagnostics::console(&socket_path, session),
        Command::Network { session } => diagnostics::network(&socket_path, session),
        Command::Download { session } => diagnostics::download(&socket_path, session),
        Command::Cookies { session } => session_state::cookies(&socket_path, session),
        Command::Storage { session } => session_state::storage(&socket_path, session),
        Command::StateExport { out, session } => {
            session_state::state_export(&socket_path, out, session)
        }
        Command::StateImport { path, session } => {
            session_state::state_import(&socket_path, path, session)
        }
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
    let act: ActResult = match response.into_result() {
        Ok(act) => act,
        Err(error) => {
            if error.code == ErrorCode::NeedsHuman
                && let Some(session) = error.session.as_deref()
            {
                write_last_session(socket_path, session);
            }
            return Err(error);
        }
    };
    write_last_session(socket_path, &act.session);
    snapshot_with_client(&client, act.session, Value::Null)
}

fn snapshot(
    socket_path: &Path,
    session: Option<String>,
    flags: SnapshotFlags,
) -> Result<CommandOutput, ProtocolError> {
    let session_id = resolve_session(socket_path, session)?;
    ensure_daemon(socket_path)?;
    let client = Client::new(socket_path.to_path_buf());
    let params = snapshot_params(&flags)?;
    snapshot_with_client(&client, session_id, params)
}

fn snapshot_params(flags: &SnapshotFlags) -> Result<Value, ProtocolError> {
    let mut params = serde_json::Map::new();
    for (name, value) in [
        ("interactive", flags.interactive),
        ("visible", flags.visible),
        ("compact", flags.compact),
        ("geometry", flags.geometry),
    ] {
        if let Some(value) = value {
            params.insert(name.to_owned(), Value::Bool(value));
        }
    }
    if let Some(raw) = &flags.depth {
        let depth: u32 = raw.parse().map_err(|_| {
            ProtocolError::new(ErrorCode::MalformedRequest, "--depth requires a number")
        })?;
        params.insert("depth".to_owned(), json!(depth));
    }
    if let Some(scope) = &flags.scope {
        params.insert("scope".to_owned(), Value::String(scope.clone()));
    }
    if let Some(raw) = &flags.max_tokens {
        let max_tokens: u32 = raw.parse().map_err(|_| {
            ProtocolError::new(
                ErrorCode::MalformedRequest,
                "--max-tokens requires a number",
            )
        })?;
        if max_tokens == 0 {
            return Err(ProtocolError::new(
                ErrorCode::MalformedRequest,
                "--max-tokens must be at least 1",
            ));
        }
        params.insert("maxTokens".to_owned(), json!(max_tokens));
    }
    Ok(if params.is_empty() {
        Value::Null
    } else {
        Value::Object(params)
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

pub(super) fn session_client(
    socket_path: &Path,
    session: Option<String>,
) -> Result<(String, Client), ProtocolError> {
    let session_id = resolve_session(socket_path, session)?;
    ensure_daemon(socket_path)?;
    Ok((session_id, Client::new(socket_path.to_path_buf())))
}

pub(super) fn encode_result<T: serde::Serialize>(
    result: &T,
    label: &str,
) -> Result<serde_json::Value, ProtocolError> {
    serde_json::to_value(result).map_err(|error| {
        ProtocolError::new(
            ErrorCode::Internal,
            format!("failed to encode {label}: {error}"),
        )
    })
}

fn snapshot_with_client(
    client: &Client,
    session_id: String,
    params: Value,
) -> Result<CommandOutput, ProtocolError> {
    let request = Request::new(verbs::SNAPSHOT, Some(session_id), params);
    let response = client.send(&request)?;
    let snapshot: SnapshotResult = response.into_result()?;
    let json = serde_json::to_value(&snapshot).map_err(|error| {
        ProtocolError::new(
            ErrorCode::Internal,
            format!("failed to encode snapshot: {error}"),
        )
    })?;
    let mut human = snapshot.snapshot;
    if snapshot.truncated {
        human.push_str(&format!(
            "\ntruncated; estimated {} tokens",
            snapshot.estimated_tokens
        ));
    }
    Ok(CommandOutput { json, human })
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
