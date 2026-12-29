use zotaka_protocol::{ErrorCode, ObserveParams, ObserveResult, ProtocolError, Request, Response};

use crate::daemon::history::delta_since;
use crate::daemon::{Daemon, lock_session, parse_params};

impl Daemon {
    pub fn handle_observe(&self, request: Request) -> Response {
        let session_context = request.session.clone();
        let params: ObserveParams = match parse_params(&request.params, "observe") {
            Ok(params) => params,
            Err(error) => {
                return Response::failure(error.with_context(session_context.as_deref(), 0));
            }
        };
        let Some(since) = params.since else {
            return Response::failure(
                ProtocolError::new(ErrorCode::MalformedRequest, "observe requires since")
                    .with_context(session_context.as_deref(), 0),
            );
        };
        let Some(session_id) = request.session else {
            return Response::failure(ProtocolError::new(
                ErrorCode::MalformedRequest,
                "observe requires a session id",
            ));
        };
        let Some(session_arc) = self.session_arc(&session_id) else {
            return Response::failure(
                ProtocolError::new(
                    ErrorCode::NotFound,
                    format!("unknown session: {session_id}"),
                )
                .session(session_id),
            );
        };
        let session = lock_session(&session_arc);
        let current = session.revision;
        if since > current {
            return Response::failure(
                ProtocolError::new(
                    ErrorCode::NotFound,
                    format!("unknown revision {since}; current revision is {current}"),
                )
                .with_context(Some(&session_id), session.generation),
            );
        }
        let Some(delta) = delta_since(&session, since) else {
            let detail = match session.revision_history.front() {
                Some(oldest) => format!(
                    "revision {since} is out of range or no longer retained; revisions {}..={current} are available",
                    oldest.revision
                ),
                None => {
                    format!("revision {since} is not available; the current revision is {current}")
                }
            };
            return Response::failure(
                ProtocolError::new(ErrorCode::NotFound, detail)
                    .with_context(Some(&session_id), session.generation),
            );
        };
        let events = if since == current {
            Vec::new()
        } else {
            session
                .events
                .iter()
                .filter(|event| event.revision() > since)
                .cloned()
                .collect()
        };
        let truncated = since != current
            && session
                .evicted_event_revision
                .is_some_and(|revision| revision > since);
        let result = ObserveResult {
            session: session_id,
            url: session.url.clone(),
            title: session.title.clone(),
            generation: session.generation,
            revision: current,
            since,
            delta,
            events,
            truncated,
        };
        Response::success(&result)
    }
}
