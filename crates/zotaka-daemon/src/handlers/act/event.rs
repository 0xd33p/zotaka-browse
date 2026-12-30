use std::time::Instant;

use zotaka_protocol::{ActionTarget, ProtocolError, SessionEvent, UploadFileInfo};

use crate::session::Session;

pub(super) fn push_action_event(
    session: &mut Session,
    op: &str,
    reference: &Option<String>,
    target: Option<ActionTarget>,
    files: &[UploadFileInfo],
    result: &Result<(), ProtocolError>,
    started: Instant,
) {
    let (role, name) = if matches!(op, "navigate" | "back" | "forward" | "reload") {
        let name = if session.title.is_empty() {
            session.url.clone()
        } else {
            session.title.clone()
        };
        ("page".to_owned(), name)
    } else {
        match target {
            Some(target) => (target.role, target.name),
            None => (String::new(), String::new()),
        }
    };
    let (ok, status, error) = match result {
        Ok(()) => (true, "ok".to_owned(), None),
        Err(error) => (
            false,
            error.code.to_string(),
            Some(format!("{}: {}", error.code, error.message)),
        ),
    };
    session.pending_events.push(SessionEvent::Action {
        revision: 0,
        op: op.to_owned(),
        reference: reference.clone(),
        role,
        name,
        url: session.url.clone(),
        ok,
        status,
        error,
        duration_ms: started.elapsed().as_millis() as u64,
        files: files.to_vec(),
    });
}
