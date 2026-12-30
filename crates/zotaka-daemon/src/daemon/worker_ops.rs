use std::path::PathBuf;
use std::time::Instant;

use zotaka_protocol::{ErrorCode, NavigationMethod, ProtocolError, WorkerRequest, WorkerResponse};

use super::Daemon;
use super::bridge::{FetchContext, SubresourceRequest, apply_session_op, fetch_subresource};
use super::deferred::DeferredFetches;
use crate::fetch::{FetchCookies, FetchMethod, prepare_body};
use crate::session::{Session, StartKind};
use crate::worker::{BridgeCall, BridgeReply, FetchReply, WorkerCallError, WorkerHandle};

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
        self.worker_call_with_deferred(session_id, session, request, None)
    }

    pub(crate) fn worker_call_with_deferred(
        &self,
        session_id: &str,
        session: &mut Session,
        request: &WorkerRequest,
        mut deferred: Option<&mut DeferredFetches>,
    ) -> Result<WorkerResponse, ProtocolError> {
        let generation_before = session.generation;
        self.ensure_worker(session)
            .map_err(|error| error.with_context(Some(session_id), generation_before))?;
        let result = {
            let Session {
                worker: worker_slot,
                state,
                uploads,
                disk_bytes,
                url: page_url,
                activity,
                diagnostics,
                pending_events,
                created_at: session_created,
                ..
            } = &mut *session;
            let Some(worker) = worker_slot.as_mut() else {
                return Err(ProtocolError::new(ErrorCode::Internal, "worker is missing")
                    .with_context(Some(session_id), generation_before));
            };
            let disk_max_bytes = self.config.disk_max_bytes;
            let max_request_body_bytes = self.config.max_request_body_bytes;
            let accept_language = self.config.accept_language.clone();
            let origin = *session_created;
            let mut bridge = |call: BridgeCall| -> BridgeReply {
                match call {
                    BridgeCall::Fetch {
                        request_id,
                        url,
                        headers,
                        kind,
                        defer,
                        method,
                        body,
                        content_type,
                        parts,
                    } => {
                        let fetch_method = match method {
                            NavigationMethod::Get => FetchMethod::Get,
                            NavigationMethod::Post => FetchMethod::Post,
                        };
                        let prepared = match prepare_body(
                            fetch_method,
                            body.as_deref(),
                            content_type.as_deref(),
                            &parts,
                            uploads,
                            max_request_body_bytes,
                        ) {
                            Ok(prepared) => prepared,
                            Err(error) => {
                                return BridgeReply::Fetch(FetchReply::Failed(error.message));
                            }
                        };
                        if defer && let Some(deferred) = deferred.as_deref_mut() {
                            let cookies = FetchCookies {
                                jar: state.cookies.clone(),
                                top_level: false,
                                site_source: page_url.clone(),
                            };
                            let activity_id = activity.begin(&url);
                            deferred.spawn(
                                request_id,
                                activity_id,
                                url,
                                kind,
                                fetch_method,
                                prepared.bytes,
                                prepared.content_type,
                                Instant::now(),
                                cookies,
                                headers,
                                accept_language.clone(),
                            );
                            return BridgeReply::Fetch(FetchReply::Pending);
                        }
                        let mut context = FetchContext {
                            state: &mut *state,
                            disk_bytes: &mut *disk_bytes,
                            disk_max_bytes,
                            activity: &mut *activity,
                            diagnostics: &mut *diagnostics,
                            pending_events: &mut *pending_events,
                            page_url: &*page_url,
                            origin,
                        };
                        let request = SubresourceRequest {
                            url,
                            headers,
                            kind,
                            method: fetch_method,
                            body,
                            content_type,
                            parts,
                        };
                        match fetch_subresource(
                            &mut context,
                            uploads,
                            max_request_body_bytes,
                            request,
                            &accept_language,
                        ) {
                            Ok(resource) => BridgeReply::Fetch(FetchReply::Ready(resource)),
                            Err(message) => BridgeReply::Fetch(FetchReply::Failed(message)),
                        }
                    }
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
