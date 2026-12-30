use std::path::Path;

use serde_json::{Value, json};
use zotaka_protocol::verbs;
use zotaka_protocol::{ActResult, ErrorCode, ProtocolError, Request};

use super::CommandOutput;
use crate::client::Client;
use crate::daemon::ensure_daemon;
use crate::session_file::{read_last_session, write_last_session};

pub(super) fn act(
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
    let result: ActResult = match response.into_result() {
        Ok(result) => result,
        Err(error) => {
            if error.code == ErrorCode::NeedsHuman
                && let Some(session) = error.session.as_deref()
            {
                write_last_session(socket_path, session);
            }
            return Err(error);
        }
    };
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
