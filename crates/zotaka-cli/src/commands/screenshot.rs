use std::path::{Path, PathBuf};

use base64::Engine as _;
use serde_json::json;
use zotaka_protocol::verbs;
use zotaka_protocol::{ErrorCode, ProtocolError, Request, ScreenshotResult};

use super::{CommandOutput, session_client};

const DEFAULT_OUT: &str = "screenshot.png";

pub(super) fn screenshot(
    socket_path: &Path,
    annotate: bool,
    out: Option<String>,
    session: Option<String>,
) -> Result<CommandOutput, ProtocolError> {
    let (session_id, client) = session_client(socket_path, session)?;
    let params = json!({ "annotate": annotate });
    let response = client.send(&Request::new(verbs::SCREENSHOT, Some(session_id), params))?;
    let result: ScreenshotResult = response.into_result()?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(result.image_base64.as_bytes())
        .map_err(|error| {
            ProtocolError::new(
                ErrorCode::Internal,
                format!("invalid screenshot base64 from daemon: {error}"),
            )
        })?;
    let path = out
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_OUT));
    std::fs::write(&path, &bytes).map_err(|error| {
        ProtocolError::new(
            ErrorCode::Internal,
            format!("failed to write screenshot {}: {error}", path.display()),
        )
    })?;
    let path_text = path.display().to_string();
    let mut json = serde_json::to_value(&result).map_err(|error| {
        ProtocolError::new(
            ErrorCode::Internal,
            format!("failed to encode screenshot result: {error}"),
        )
    })?;
    if let Some(object) = json.as_object_mut() {
        object.insert(
            "path".to_owned(),
            serde_json::Value::String(path_text.clone()),
        );
    }
    let mut lines = vec![format!(
        "wrote {} ({}x{})",
        path_text, result.width, result.height
    )];
    for annotation in &result.annotations {
        lines.push(format!(
            "{}. {} {} \"{}\" [box={},{} {}x{}]",
            annotation.number,
            annotation.reference,
            annotation.role,
            annotation.name,
            annotation.bounds.x,
            annotation.bounds.y,
            annotation.bounds.width,
            annotation.bounds.height
        ));
    }
    Ok(CommandOutput {
        json,
        human: lines.join("\n"),
    })
}
