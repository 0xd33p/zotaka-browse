use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use zotaka_protocol::{
    ErrorCode, ProtocolError, SessionOp, SessionReply, WorkerRequest, WorkerResponse,
};

use super::Daemon;
use crate::fetch;
use crate::session::{NetworkActivity, Session, StartKind};
use crate::state::{SessionState, same_site};
use crate::worker::{BridgeCall, BridgeReply, FetchedSubresource, WorkerCallError, WorkerHandle};

impl Daemon {
    pub(crate) fn ensure_worker(&self, session: &mut Session) -> Result<(), ProtocolError> {
        if session.worker.is_some() {
            return Ok(());
        }
        let started = Instant::now();
        if let Some(worker) = self.pool.claim() {
            let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
            self.metrics.record_warm_start(elapsed_ms);
            self.adopt_worker(session, worker, StartKind::Warm, elapsed_ms);
            return Ok(());
        }
        match WorkerHandle::spawn(
            &self.config,
            self.cgroup_root.as_ref(),
            self.posture.namespaces,
        ) {
            Ok(worker) => {
                let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
                self.metrics.record_spawn();
                self.metrics.record_cold_start(elapsed_ms);
                self.adopt_worker(session, worker, StartKind::Cold, elapsed_ms);
                Ok(())
            }
            Err(error) => {
                self.metrics.record_spawn_error(error.clone());
                Err(ProtocolError::new(
                    ErrorCode::WorkerCrashed,
                    format!("failed to start worker: {error}"),
                )
                .retryable(false))
            }
        }
    }

    fn adopt_worker(
        &self,
        session: &mut Session,
        worker: WorkerHandle,
        kind: StartKind,
        elapsed_ms: f64,
    ) {
        session.worker = Some(worker);
        session.start = Some(kind);
        session.start_ms = (elapsed_ms * 1000.0).round() / 1000.0;
        session.tabs = 1;
        session.generation = 0;
    }

    pub(crate) fn worker_call(
        &self,
        session_id: &str,
        session: &mut Session,
        request: &WorkerRequest,
    ) -> Result<WorkerResponse, ProtocolError> {
        let generation_before = session.generation;
        self.ensure_worker(session)
            .map_err(|error| error.with_context(Some(session_id), generation_before))?;
        let result = {
            let Session {
                worker: worker_slot,
                state,
                disk_bytes,
                url: page_url,
                activity,
                ..
            } = &mut *session;
            let Some(worker) = worker_slot.as_mut() else {
                return Err(ProtocolError::new(ErrorCode::Internal, "worker is missing")
                    .with_context(Some(session_id), generation_before));
            };
            let disk_max_bytes = self.config.disk_max_bytes;
            let mut bridge = |call: BridgeCall| -> BridgeReply {
                match call {
                    BridgeCall::Fetch { url, headers } => BridgeReply::Fetch(fetch_subresource(
                        &mut *state,
                        disk_bytes,
                        disk_max_bytes,
                        &mut *activity,
                        &*page_url,
                        &url,
                        &headers,
                    )),
                    BridgeCall::Session(op) => {
                        let reply = apply_session_op(&mut *state, &mut *page_url, op);
                        BridgeReply::Session(reply)
                    }
                }
            };
            worker.call(request, &mut bridge)
        };
        match result {
            Ok(response) => Ok(response),
            Err(WorkerCallError::Worker { code, message }) => {
                Err(ProtocolError::new(code, message)
                    .with_context(Some(session_id), generation_before))
            }
            Err(WorkerCallError::Crashed { oom, detail }) => {
                self.metrics.record_crash();
                session.reset_after_crash();
                let message = if oom {
                    format!("worker crashed: out of memory (cgroup memory.max); {detail}")
                } else {
                    format!("worker crashed: {detail}")
                };
                let mut error =
                    ProtocolError::new(ErrorCode::WorkerCrashed, message).retryable(true);
                if oom {
                    error = error.retry_after(self.config.retry_after_seconds);
                }
                Err(error.with_context(Some(session_id), generation_before))
            }
            Err(WorkerCallError::Malformed { detail }) => {
                self.metrics.record_crash();
                session.reset_after_crash();
                Err(ProtocolError::new(
                    ErrorCode::WorkerCrashed,
                    format!("worker protocol failure: {detail}"),
                )
                .retryable(true)
                .with_context(Some(session_id), generation_before))
            }
        }
    }

    pub(crate) fn quota_error(
        &self,
        session_id: &str,
        generation: u64,
        message: String,
    ) -> ProtocolError {
        ProtocolError::new(ErrorCode::QuotaExceeded, message)
            .retryable(true)
            .retry_after(self.config.retry_after_seconds)
            .with_context(Some(session_id), generation)
    }

    pub(crate) fn state_dir(&self) -> Option<PathBuf> {
        self.config.state_dir.clone()
    }

    pub(crate) fn reap_idle(&self) {
        if self.config.idle_timeout.is_zero() {
            return;
        }
        let candidates: Vec<(String, Arc<Mutex<Session>>)> = {
            let map = self.lock_sessions();
            map.iter()
                .map(|(id, session)| (id.clone(), Arc::clone(session)))
                .collect()
        };
        for (id, session_arc) in candidates {
            let Ok(mut session) = session_arc.try_lock() else {
                continue;
            };
            if session.last_activity.elapsed() < self.config.idle_timeout {
                continue;
            }
            let still_registered = {
                let map = self.lock_sessions();
                map.get(&id)
                    .is_some_and(|current| Arc::ptr_eq(current, &session_arc))
            };
            if !still_registered {
                continue;
            }
            if let Some(state_dir) = &self.config.state_dir {
                let _ = session.state.save(state_dir, &id);
            }
            if let Some(mut worker) = session.worker.take() {
                worker.terminate();
            }
            self.metrics.sessions_reaped.fetch_add(1, Ordering::SeqCst);
            self.lock_sessions().remove(&id);
        }
    }
}

fn fetch_subresource(
    state: &mut SessionState,
    disk_bytes: &mut u64,
    disk_max_bytes: u64,
    activity: &mut NetworkActivity,
    page_url: &str,
    url: &str,
    headers: &[(String, String)],
) -> Result<FetchedSubresource, String> {
    let same_site = !page_url.is_empty() && same_site(page_url, url);
    let cookie_header = state.cookie_header(url, false, same_site);
    let request_id = activity.begin(url);
    let fetched = fetch::fetch_resource(url, cookie_header.as_deref(), headers);
    activity.finish(request_id);
    let fetched = fetched.map_err(|error| error.message)?;
    let body_len = fetched.body.len() as u64;
    if disk_max_bytes > 0 && disk_bytes.saturating_add(body_len) > disk_max_bytes {
        return Err(format!(
            "session disk quota exceeded on subresource: {} bytes over limit {}",
            disk_bytes.saturating_add(body_len),
            disk_max_bytes
        ));
    }
    *disk_bytes = disk_bytes.saturating_add(body_len);
    for header in &fetched.set_cookies {
        state.cookies.apply_set_cookie(header, &fetched.url);
    }
    Ok(FetchedSubresource {
        url: fetched.url,
        status: fetched.status,
        status_text: fetched.status_text,
        headers: fetched.headers,
        body: fetched.body,
    })
}

fn apply_session_op(
    state: &mut SessionState,
    page_url: &mut String,
    op: SessionOp,
) -> SessionReply {
    match op {
        SessionOp::HistoryPush { url, state: value } => {
            let reply = state.apply_session_op(SessionOp::HistoryPush {
                url: url.clone(),
                state: value,
            });
            if matches!(reply, SessionReply::Ok) {
                *page_url = url;
            }
            reply
        }
        SessionOp::HistoryReplace { url, state: value } => {
            let reply = state.apply_session_op(SessionOp::HistoryReplace {
                url: url.clone(),
                state: value,
            });
            if matches!(reply, SessionReply::Ok) {
                *page_url = url;
            }
            reply
        }
        SessionOp::HistoryGo { delta } => {
            let reply = state.apply_session_op(SessionOp::HistoryGo { delta });
            if let SessionReply::HistoryMove {
                moved: true, url, ..
            } = &reply
            {
                *page_url = url.clone();
            }
            reply
        }
        other => state.apply_session_op(other),
    }
}
