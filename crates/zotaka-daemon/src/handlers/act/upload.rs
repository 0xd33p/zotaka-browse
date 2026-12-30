use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use zotaka_protocol::{
    ActionRequest, ErrorCode, ProtocolError, UploadFileInfo, WorkerRequest, WorkerResponse,
};

use super::action::ActionOutcome;
use crate::daemon::Daemon;
use crate::handlers::PageErrors;
use crate::session::Session;
use crate::uploads::{UploadedFile, mime_for_path};

pub(super) fn apply_upload(
    daemon: &Daemon,
    session_id: &str,
    session: &mut Session,
    action: ActionRequest,
    errors: &mut PageErrors,
) -> Result<ActionOutcome, ProtocolError> {
    let reference = action
        .reference
        .ok_or_else(|| ProtocolError::new(ErrorCode::MalformedRequest, "upload requires a ref"))?;
    let paths = upload_paths(&action.args).ok_or_else(|| {
        ProtocolError::new(
            ErrorCode::MalformedRequest,
            "upload requires args.paths with at least one absolute path",
        )
    })?;
    let mut uploaded = Vec::with_capacity(paths.len());
    let mut total_bytes = 0u64;
    for (index, text) in paths.iter().enumerate() {
        if text.is_empty() || !Path::new(text).is_absolute() {
            return Err(ProtocolError::new(
                ErrorCode::MalformedRequest,
                format!("upload path must be an absolute path: {text:?}"),
            ));
        }
        let metadata = fs::metadata(text).map_err(|error| {
            ProtocolError::new(
                ErrorCode::NotFound,
                format!("upload path not found: {text} ({error})"),
            )
        })?;
        if !metadata.is_file() {
            return Err(ProtocolError::new(
                ErrorCode::Unsupported,
                format!("upload path is not a regular file: {text}"),
            ));
        }
        let size = metadata.len();
        if daemon.config.upload_max_file_bytes > 0 && size > daemon.config.upload_max_file_bytes {
            return Err(ProtocolError::new(
                ErrorCode::QuotaExceeded,
                format!(
                    "upload file exceeds {} bytes limit: {text} ({size} bytes)",
                    daemon.config.upload_max_file_bytes
                ),
            )
            .retryable(false));
        }
        total_bytes = total_bytes.saturating_add(size);
        let path = Path::new(text);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "upload".to_owned());
        let id = session.uploads.next_id() + index as u64;
        let info = UploadFileInfo {
            id,
            name,
            size,
            content_type: mime_for_path(path),
        };
        uploaded.push(UploadedFile {
            path: path.to_path_buf(),
            info,
        });
    }
    if daemon.config.disk_max_bytes > 0
        && session.disk_bytes.saturating_add(total_bytes) > daemon.config.disk_max_bytes
    {
        return Err(daemon.quota_error(
            session_id,
            session.generation,
            format!(
                "session disk quota exceeded by upload: {} bytes requested over limit {}",
                session.disk_bytes.saturating_add(total_bytes),
                daemon.config.disk_max_bytes
            ),
        ));
    }
    let worker_files: Vec<Value> = uploaded
        .iter()
        .map(|file| {
            json!({
                "id": file.info.id,
                "name": file.info.name,
                "size": file.info.size,
                "type": file.info.content_type,
            })
        })
        .collect();
    let args = serde_json::to_string(&json!({ "files": worker_files })).map_err(|error| {
        ProtocolError::new(
            ErrorCode::Internal,
            format!("failed to encode upload metadata: {error}"),
        )
    })?;
    let request = WorkerRequest::Act {
        op: "upload".to_owned(),
        reference: Some(reference),
        args,
    };
    let response = daemon.worker_call(session_id, session, &request)?;
    match response {
        WorkerResponse::Acted {
            navigation,
            reload,
            page_errors,
            target,
        } => {
            let files: Vec<UploadFileInfo> =
                uploaded.iter().map(|file| file.info.clone()).collect();
            session.uploads.commit(uploaded);
            session.disk_bytes = session.disk_bytes.saturating_add(total_bytes);
            errors.same_document(page_errors);
            session.activity.touch();
            Ok(ActionOutcome {
                navigation,
                reload,
                target,
                files,
            })
        }
        other => Err(ProtocolError::new(
            ErrorCode::Internal,
            format!("unexpected worker response: {other:?}"),
        )
        .with_context(Some(session_id), session.generation)),
    }
}

fn upload_paths(args: &Value) -> Option<Vec<String>> {
    if let Some(entries) = args
        .get("paths")
        .or_else(|| args.get("files"))
        .and_then(Value::as_array)
    {
        if entries.is_empty() {
            return None;
        }
        let mut paths = Vec::with_capacity(entries.len());
        for entry in entries {
            paths.push(entry.as_str()?.to_owned());
        }
        return Some(paths);
    }
    let single = args.get("path").and_then(Value::as_str)?;
    (!single.is_empty()).then(|| vec![single.to_owned()])
}
