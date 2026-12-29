use std::path::PathBuf;
use std::time::Instant;

use zotaka_protocol::{ErrorCode, ProtocolError, WorkerRequest, WorkerResponse};

use super::Daemon;
use super::bridge::{apply_session_op, fetch_subresource};
use crate::session::{Session, StartKind};
use crate::worker::{BridgeCall, BridgeReply, WorkerCallError, WorkerHandle};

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
}
