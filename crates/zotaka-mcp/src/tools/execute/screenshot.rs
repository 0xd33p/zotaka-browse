use serde_json::{Map, Value, json};
use zotaka_protocol::{Request, verbs};

use super::{Outcome, ToolRequest, error_outcome, finish, require_session, text_content};
use crate::tools::validate::bool_arg;

pub(super) fn screenshot(
    request: &ToolRequest<'_>,
    args: &Map<String, Value>,
) -> Result<Outcome, super::Failure> {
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

pub(super) fn screenshot_content(result: &Value) -> Vec<Value> {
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
