use std::path::Path;

use serde_json::{Map, Value, json};
use zotaka_protocol::verbs;
use zotaka_protocol::{ErrorCode, ObserveResult, ProtocolError, Request, SessionEvent, WaitResult};

use super::{CommandOutput, encode_result, session_client};

pub struct WaitFlags {
    pub selector: Option<String>,
    pub text: Option<String>,
    pub text_gone: Option<String>,
    pub state: Option<String>,
    pub network_quiet: bool,
    pub timeout_ms: Option<String>,
    pub session: Option<String>,
}

pub(super) fn wait(socket_path: &Path, flags: WaitFlags) -> Result<CommandOutput, ProtocolError> {
    let mut condition = Map::new();
    if let Some(selector) = flags.selector {
        condition.insert("selector".to_owned(), Value::String(selector));
    }
    if let Some(text) = flags.text {
        condition.insert("text".to_owned(), Value::String(text));
    }
    if let Some(text_gone) = flags.text_gone {
        condition.insert("textGone".to_owned(), Value::String(text_gone));
    }
    if let Some(state) = flags.state {
        condition.insert("state".to_owned(), Value::String(state));
    }
    if flags.network_quiet {
        condition.insert("networkQuiet".to_owned(), Value::Bool(true));
    }
    let mut params = Map::new();
    params.insert("condition".to_owned(), Value::Object(condition));
    if let Some(raw_timeout) = flags.timeout_ms {
        let timeout: u64 = raw_timeout.parse().map_err(|_| {
            ProtocolError::new(
                ErrorCode::MalformedRequest,
                "--timeout-ms requires a non-negative integer",
            )
        })?;
        params.insert("timeoutMs".to_owned(), json!(timeout));
    }
    let (session_id, client) = session_client(socket_path, flags.session)?;
    let response = client.send(&Request::new(
        verbs::WAIT,
        Some(session_id),
        Value::Object(params),
    ))?;
    let result: WaitResult = response.into_result()?;
    let json = encode_result(&result, "wait result")?;
    let mut lines = vec![
        format!("settled: {}", result.settled),
        format!("url: {}", result.url),
        format!("title: {}", result.title),
        format!(
            "generation: {} revision: {}",
            result.generation, result.revision
        ),
        format!(
            "pendingRequests: {} pageErrors: {}",
            result.pending_requests.len(),
            result.page_errors.len()
        ),
    ];
    for error in &result.page_errors {
        lines.push(format!(
            "pageError: {}: {}",
            error.kind.as_name(),
            error.message
        ));
    }
    Ok(CommandOutput {
        json,
        human: lines.join("\n"),
    })
}

pub(super) fn observe(
    socket_path: &Path,
    since: Option<String>,
    session: Option<String>,
) -> Result<CommandOutput, ProtocolError> {
    let raw_since = since.ok_or_else(|| {
        ProtocolError::new(
            ErrorCode::MalformedRequest,
            "observe requires --since <revision>",
        )
    })?;
    let since: u64 = raw_since.parse().map_err(|_| {
        ProtocolError::new(
            ErrorCode::MalformedRequest,
            "--since requires a non-negative revision number",
        )
    })?;
    let (session_id, client) = session_client(socket_path, session)?;
    let response = client.send(&Request::new(
        verbs::OBSERVE,
        Some(session_id),
        json!({ "since": since }),
    ))?;
    let result: ObserveResult = response.into_result()?;
    let json = encode_result(&result, "observe result")?;
    Ok(CommandOutput {
        json,
        human: format_observe(&result),
    })
}

fn format_observe(result: &ObserveResult) -> String {
    let mut lines = vec![
        format!("url: {}", result.url),
        format!("title: {}", result.title),
        format!(
            "revision: {} since: {}{}",
            result.revision,
            result.since,
            if result.truncated { " truncated" } else { "" }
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
    lines.push(format!("events: {}", result.events.len()));
    for event in &result.events {
        lines.push(format_event(event));
    }
    lines.join("\n")
}

fn format_event(event: &SessionEvent) -> String {
    match event {
        SessionEvent::Action {
            revision,
            op,
            reference,
            role,
            name,
            url,
            ok,
            status,
            error,
            duration_ms,
            ..
        } => {
            let target = reference
                .as_ref()
                .map(|reference| format!(" {reference}"))
                .unwrap_or_default();
            let label = match (role.is_empty(), name.is_empty()) {
                (true, true) => String::new(),
                (false, true) => format!(" {role}"),
                (true, false) => format!(" \"{name}\""),
                (false, false) => format!(" {role} \"{name}\""),
            };
            let outcome = if *ok {
                status.clone()
            } else {
                format!("error {}", error.clone().unwrap_or_default())
            };
            format!("[{revision}] action {op}{target}{label} -> {url}: {outcome} ({duration_ms}ms)")
        }
        SessionEvent::Navigation {
            revision,
            url,
            title,
            generation,
        } => format!("[{revision}] navigation {url} \"{title}\" generation {generation}"),
        SessionEvent::Console {
            revision,
            id,
            level,
            message,
            at_ms,
        } => format!(
            "[{revision}] console #{id} {} {message} ({at_ms}ms)",
            level.as_name()
        ),
        SessionEvent::Network {
            revision,
            id,
            url,
            method,
            kind,
            status,
            bytes,
            duration_ms,
            ..
        } => format!(
            "[{revision}] network #{id} {method} {url} {kind} {status} {bytes}B {duration_ms}ms"
        ),
    }
}
