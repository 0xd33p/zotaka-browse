use zotaka_protocol::{
    ActionRequest, ActionTarget, ErrorCode, NavigationTarget, ProtocolError, UploadFileInfo,
    WorkerRequest, WorkerResponse,
};

use super::upload::apply_upload;
use crate::daemon::Daemon;
use crate::handlers::PageErrors;
use crate::session::Session;

pub(super) struct ActionOutcome {
    pub navigation: Option<NavigationTarget>,
    pub reload: bool,
    pub target: Option<ActionTarget>,
    pub files: Vec<UploadFileInfo>,
}

pub(super) fn apply_action(
    daemon: &Daemon,
    session_id: &str,
    session: &mut Session,
    action: ActionRequest,
    errors: &mut PageErrors,
) -> Result<ActionOutcome, ProtocolError> {
    if action.op == "upload" {
        return apply_upload(daemon, session_id, session, action, errors);
    }
    let args = serde_json::to_string(&action.args).map_err(|error| {
        ProtocolError::new(
            ErrorCode::MalformedRequest,
            format!("invalid action args: {error}"),
        )
    })?;
    let request = WorkerRequest::Act {
        op: action.op,
        reference: action.reference,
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
            errors.same_document(page_errors);
            session.activity.touch();
            Ok(ActionOutcome {
                navigation,
                reload,
                target,
                files: Vec::new(),
            })
        }
        other => Err(ProtocolError::new(
            ErrorCode::Internal,
            format!("unexpected worker response: {other:?}"),
        )
        .with_context(Some(session_id), session.generation)),
    }
}
