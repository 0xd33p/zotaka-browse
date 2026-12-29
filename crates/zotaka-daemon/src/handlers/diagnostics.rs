use zotaka_protocol::{ConsoleResult, DownloadResult, NetworkResult, Request, Response};

use crate::daemon::{Daemon, lock_session};

impl Daemon {
    pub fn handle_console(&self, request: Request) -> Response {
        let (session_id, session_arc) = match self.require_session(&request, "console") {
            Ok(found) => found,
            Err(error) => return Response::failure(error),
        };
        let session = lock_session(&session_arc);
        Response::success(&ConsoleResult {
            session: session_id,
            messages: session.diagnostics.console.iter().cloned().collect(),
        })
    }

    pub fn handle_network(&self, request: Request) -> Response {
        let (session_id, session_arc) = match self.require_session(&request, "network") {
            Ok(found) => found,
            Err(error) => return Response::failure(error),
        };
        let session = lock_session(&session_arc);
        Response::success(&NetworkResult {
            session: session_id,
            requests: session.diagnostics.network.iter().cloned().collect(),
        })
    }

    pub fn handle_download(&self, request: Request) -> Response {
        let (session_id, session_arc) = match self.require_session(&request, "download") {
            Ok(found) => found,
            Err(error) => return Response::failure(error),
        };
        let session = lock_session(&session_arc);
        Response::success(&DownloadResult {
            session: session_id,
            downloads: session.diagnostics.downloads.iter().cloned().collect(),
        })
    }
}
