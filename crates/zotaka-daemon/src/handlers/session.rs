use serde_json::{Value, json};
use zotaka_protocol::{
    CookiesResult, ErrorCode, ProtocolError, Request, Response, SnapshotOptions, SnapshotResult,
    WorkerRequest, WorkerResponse,
};

use crate::daemon::{Daemon, lock_session, parse_snapshot_options};
use crate::posture::WorkerProcPosture;

impl Daemon {
    pub fn handle_snapshot(&self, request: Request) -> Response {
        let Some(session_id) = request.session else {
            return Response::failure(ProtocolError::new(
                ErrorCode::MalformedRequest,
                "snapshot requires a session id",
            ));
        };
        let options: SnapshotOptions = match parse_snapshot_options(&request.params) {
            Ok(options) => options,
            Err(error) => {
                return Response::failure(error.with_context(Some(&session_id), 0));
            }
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
        session.touch();
        let generation_before = session.generation;
        let default_options = options == SnapshotOptions::default();
        let worker_request = WorkerRequest::Snapshot { options };
        let response = self.worker_call(&session_id, &mut session, &worker_request);
        let snapshot = match response {
            Ok(WorkerResponse::Snapshot {
                url,
                title,
                generation,
                text,
                tree,
                next_ref,
                page_errors,
                console,
            }) => {
                session.url = url.clone();
                session.title = title.clone();
                session.generation = generation;
                session.ref_floor = session.ref_floor.max(next_ref);
                let revision = if default_options {
                    let delta = crate::daemon::delta::record_observation(
                        &mut session,
                        &tree,
                        generation,
                        &url,
                        &title,
                        false,
                    );
                    delta.revision
                } else {
                    session.revision
                };
                SnapshotResult {
                    session: session_id.clone(),
                    url,
                    title,
                    generation,
                    revision,
                    snapshot: text,
                    page_errors,
                    console,
                }
            }
            Ok(other) => {
                return Response::failure(
                    ProtocolError::new(
                        ErrorCode::Internal,
                        format!("unexpected worker response: {other:?}"),
                    )
                    .with_context(Some(&session_id), generation_before),
                );
            }
            Err(error) => return Response::failure(error),
        };
        drop(session);
        Response::success(&snapshot)
    }

    pub fn handle_page_open(&self, request: Request) -> Response {
        let Some(session_id) = request.session else {
            return Response::failure(ProtocolError::new(
                ErrorCode::MalformedRequest,
                "page.open requires a session id",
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
        session.touch();
        if session.tabs >= self.config.max_tabs {
            return Response::failure(self.quota_error(
                &session_id,
                session.generation,
                format!(
                    "session tab limit reached: {} of {}",
                    session.tabs, self.config.max_tabs
                ),
            ));
        }
        let response = self.worker_call(&session_id, &mut session, &WorkerRequest::OpenPage);
        match response {
            Ok(WorkerResponse::PageOpened {
                tabs,
                page_create_us,
            }) => {
                session.tabs = tabs;
                Response::success(&json!({
                    "session": session_id,
                    "tabs": tabs,
                    "page": tabs.saturating_sub(1),
                    "page_create_ms": page_create_us as f64 / 1000.0,
                }))
            }
            Ok(other) => Response::failure(
                ProtocolError::new(
                    ErrorCode::Internal,
                    format!("unexpected worker response: {other:?}"),
                )
                .with_context(Some(&session_id), session.generation),
            ),
            Err(error) => Response::failure(error),
        }
    }

    pub fn handle_session_close(&self, request: Request) -> Response {
        let Some(session_id) = request.session else {
            return Response::failure(ProtocolError::new(
                ErrorCode::MalformedRequest,
                "session.close requires a session id",
            ));
        };
        if self.close_session_by_id(&session_id) {
            Response::success(&json!({ "closed": true, "session": session_id }))
        } else {
            Response::failure(
                ProtocolError::new(
                    ErrorCode::NotFound,
                    format!("unknown session: {session_id}"),
                )
                .session(session_id),
            )
        }
    }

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
