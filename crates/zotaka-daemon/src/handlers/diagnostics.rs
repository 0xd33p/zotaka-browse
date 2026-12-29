use zotaka_protocol::{
    ConsoleResult, DownloadResult, ErrorCode, NetworkResult, ProtocolError, Request, Response,
};

use crate::daemon::{Daemon, lock_session};

impl Daemon {
    pub fn handle_console(&self, request: Request) -> Response {
        let Some(session_id) = request.session.clone() else {
            return missing_session("console");
        };
        let Some(session_arc) = self.session_arc(&session_id) else {
            return unknown_session(session_id);
        };
        let session = lock_session(&session_arc);
        Response::success(&ConsoleResult {
            session: session_id,
            messages: session.diagnostics.console.iter().cloned().collect(),
        })
    }

    pub fn handle_network(&self, request: Request) -> Response {
        let Some(session_id) = request.session.clone() else {
            return missing_session("network");
        };
        let Some(session_arc) = self.session_arc(&session_id) else {
            return unknown_session(session_id);
        };
        let session = lock_session(&session_arc);
        Response::success(&NetworkResult {
            session: session_id,
            requests: session.diagnostics.network.iter().cloned().collect(),
        })
    }

    pub fn handle_download(&self, request: Request) -> Response {
        let Some(session_id) = request.session.clone() else {
            return missing_session("download");
        };
        let Some(session_arc) = self.session_arc(&session_id) else {
            return unknown_session(session_id);
        };
        let session = lock_session(&session_arc);
        Response::success(&DownloadResult {
            session: session_id,
            downloads: session.diagnostics.downloads.iter().cloned().collect(),
        })
    }
}

fn missing_session(verb: &str) -> Response {
    Response::failure(ProtocolError::new(
        ErrorCode::MalformedRequest,
        format!("{verb} requires a session id"),
    ))
}

fn unknown_session(session_id: String) -> Response {
    Response::failure(
        ProtocolError::new(
            ErrorCode::NotFound,
            format!("unknown session: {session_id}"),
        )
        .session(session_id),
    )
}
