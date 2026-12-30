use zotaka_protocol::{
    ActResult, ErrorCode, ProtocolError, SnapshotOptions, WorkerRequest, WorkerResponse,
};

use crate::daemon::Daemon;
use crate::daemon::delta::record_observation;
use crate::handlers::PageErrors;
use crate::session::Session;

pub(crate) fn observe_state(
    daemon: &Daemon,
    session_id: &str,
    session: &mut Session,
    errors: &mut PageErrors,
    executed: bool,
    settled: bool,
    pending: Vec<String>,
) -> Result<ActResult, ProtocolError> {
    let request = WorkerRequest::Snapshot {
        options: SnapshotOptions::default(),
    };
    let response = daemon.worker_call(session_id, session, &request)?;
    match response {
        WorkerResponse::Snapshot {
            url,
            title,
            generation,
            text: _,
            tree,
            next_ref,
            truncated: _,
            estimated_tokens: _,
            incomplete: _,
            page_errors,
            console,
        } => {
            session.url = url.clone();
            session.title = title.clone();
            session.generation = generation;
            session.ref_floor = session.ref_floor.max(next_ref);
            errors.same_document(page_errors);
            let at_ms = session.origin_ms();
            let mut console_events = session
                .diagnostics
                .record_console(generation, &console, at_ms);
            session.pending_events.append(&mut console_events);
            let delta = record_observation(session, &tree, generation, &url, &title, executed);
            let page_errors = errors.take_all();
            Ok(ActResult {
                session: session_id.to_owned(),
                url,
                title,
                generation,
                revision: delta.revision,
                delta,
                settled,
                pending_requests: pending,
                page_errors,
            })
        }
        other => Err(ProtocolError::new(
            ErrorCode::Internal,
            format!("unexpected worker response: {other:?}"),
        )
        .with_context(Some(session_id), session.generation)),
    }
}
