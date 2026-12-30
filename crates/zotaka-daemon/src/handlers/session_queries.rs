use serde_json::{Value, json};
use zotaka_protocol::{CookiesResult, ErrorCode, ProtocolError, Request, Response};

use crate::daemon::{Daemon, lock_session};
use crate::posture::WorkerProcPosture;

impl Daemon {
    pub fn handle_session_status(&self, request: Request) -> Response {
        let Some(session_id) = request.session else {
            return Response::failure(ProtocolError::new(
                ErrorCode::MalformedRequest,
                "session.status requires a session id",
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
        let mut session = lock_session(&session_arc);
        let worker_pid = session.worker.as_ref().map(|worker| worker.pid());
        let start = session.start.map(|kind| kind.as_str());
        let start_ms = session.start.map(|_| session.start_ms);
        let ready = session.worker.as_ref().map(|worker| worker.ready().clone());
        let page_create_ms = ready
            .as_ref()
            .map(|worker| worker.page_create_us as f64 / 1000.0);
        let cgroup = session
            .worker
            .as_ref()
            .and_then(|worker| worker.cgroup_path());
        let proc = worker_pid.and_then(WorkerProcPosture::observe);
        let cookies = session.state.cookies.legacy_map();
        let storage = session.state.storage_result(&session_id);
        let human_help = session.human_help.clone();
        let payload: Value = json!({
            "session": session_id,
            "worker_pid": worker_pid,
            "start": start,
            "start_ms": start_ms,
            "page_create_ms": page_create_ms,
            "generation": session.generation,
            "revision": session.revision,
            "url": session.url,
            "title": session.title,
            "tabs": session.tabs,
            "max_tabs": self.config.max_tabs,
            "cookies": cookies,
            "storage": {
                "localStorage": &storage.local_storage,
                "sessionStorage": &storage.session_storage,
            },
            "disk_bytes": session.disk_bytes,
            "disk_max_bytes": self.config.disk_max_bytes,
            "paints": session.paints,
            "needs_human": human_help,
            "idle_ms": session.last_activity.elapsed().as_millis() as u64,
            "idle_timeout_ms": self.config.idle_timeout_ms(),
            "cgroup": cgroup,
            "worker": ready,
            "proc": proc,
        });
        Response::success(&payload)
    }

    pub fn handle_cookies(&self, request: Request) -> Response {
        let Some(session_id) = request.session else {
            return Response::failure(ProtocolError::new(
                ErrorCode::MalformedRequest,
                "cookies requires a session id",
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
        let mut session = lock_session(&session_arc);
        let cookies = session.state.cookies.cookies_info();
        Response::success(&CookiesResult {
            session: session_id,
            cookies,
        })
    }

    pub fn handle_storage(&self, request: Request) -> Response {
        let Some(session_id) = request.session else {
            return Response::failure(ProtocolError::new(
                ErrorCode::MalformedRequest,
                "storage requires a session id",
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
        Response::success(&session.state.storage_result(&session_id))
    }
}
