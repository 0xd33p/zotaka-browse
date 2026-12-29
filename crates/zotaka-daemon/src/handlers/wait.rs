use std::time::{Duration, Instant};

use zotaka_protocol::{
    ErrorCode, ProtocolError, Request, Response, WaitCheck, WaitParams, WaitResult, WorkerRequest,
    WorkerResponse,
};

use crate::daemon::deferred::DeferredFetches;
use crate::daemon::{Daemon, lock_session, parse_params};
use crate::handlers::PageErrors;
use crate::handlers::act::observe;
use crate::session::Session;

impl Daemon {
    pub fn handle_wait(&self, request: Request) -> Response {
        let session_context = request.session.clone();
        let params: WaitParams = match parse_params(&request.params, "wait") {
            Ok(params) => params,
            Err(error) => {
                return Response::failure(error.with_context(session_context.as_deref(), 0));
            }
        };
        let check = match params.condition.resolve() {
            Ok(check) => check,
            Err(message) => {
                return Response::failure(
                    ProtocolError::new(ErrorCode::MalformedRequest, message)
                        .with_context(session_context.as_deref(), 0),
                );
            }
        };
        let timeout_ms = params
            .timeout_ms
            .unwrap_or(self.config.wait_timeout.as_millis() as u64);
        if timeout_ms == 0 {
            return Response::failure(
                ProtocolError::new(
                    ErrorCode::MalformedRequest,
                    "wait timeoutMs must be greater than zero",
                )
                .with_context(session_context.as_deref(), 0),
            );
        }
        let Some(session_id) = request.session else {
            return Response::failure(ProtocolError::new(
                ErrorCode::MalformedRequest,
                "wait requires a session id",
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
        match self.run_wait(&session_id, &mut session, &check, timeout_ms) {
            Ok(result) => Response::success(&result),
            Err(error) => Response::failure(error),
        }
    }

    fn run_wait(
        &self,
        session_id: &str,
        session: &mut Session,
        check: &WaitCheck,
        timeout_ms: u64,
    ) -> Result<WaitResult, ProtocolError> {
        let quiet = self.config.settle_quiet;
        let poll = self.config.wait_poll.max(Duration::from_millis(1));
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let mut deferred = DeferredFetches::default();
        let mut errors = PageErrors::new();
        loop {
            let deliveries = deferred.drain(session, self.config.disk_max_bytes);
            let request = WorkerRequest::WaitStep {
                check: check.clone(),
                deliveries,
            };
            let response = match self.worker_call_with_deferred(
                session_id,
                session,
                &request,
                Some(&mut deferred),
            ) {
                Ok(response) => response,
                Err(error) => {
                    deferred.abandon(session);
                    return Err(error);
                }
            };
            let (met, check_error, generation) = match response {
                WorkerResponse::WaitStepped {
                    met,
                    check_error,
                    url,
                    title,
                    generation,
                    page_errors,
                    console,
                } => {
                    session.url = url;
                    session.title = title;
                    session.generation = generation;
                    errors.same_document(page_errors);
                    let at_ms = session.origin_ms();
                    let mut console_events = session
                        .diagnostics
                        .record_console(generation, &console, at_ms);
                    session.pending_events.append(&mut console_events);
                    (met, check_error, generation)
                }
                other => {
                    deferred.abandon(session);
                    let generation = session.generation;
                    return Err(ProtocolError::new(
                        ErrorCode::Internal,
                        format!("unexpected worker response: {other:?}"),
                    )
                    .with_context(Some(session_id), generation));
                }
            };
            if let Some(check_error) = check_error {
                deferred.abandon(session);
                return Err(ProtocolError::new(ErrorCode::MalformedRequest, check_error)
                    .with_context(Some(session_id), generation));
            }
            let settled_now = session.activity.in_flight.is_empty()
                && session.activity.last_activity.elapsed() >= quiet;
            let condition_met = match check {
                WaitCheck::NetworkQuiet => settled_now,
                _ => met && settled_now,
            };
            if condition_met {
                deferred.abandon(session);
                let observed = observe::observe_state(
                    self,
                    session_id,
                    session,
                    &mut errors,
                    false,
                    true,
                    Vec::new(),
                )?;
                return Ok(WaitResult {
                    session: session_id.to_owned(),
                    url: observed.url,
                    title: observed.title,
                    generation: observed.generation,
                    revision: observed.revision,
                    settled: true,
                    pending_requests: Vec::new(),
                    page_errors: observed.page_errors,
                });
            }
            let now = Instant::now();
            if now >= deadline {
                let pending = session.activity.pending_urls();
                deferred.abandon(session);
                let _ = observe::observe_state(
                    self,
                    session_id,
                    session,
                    &mut errors,
                    false,
                    false,
                    pending.clone(),
                );
                let mut message = format!(
                    "wait timed out after {timeout_ms} ms waiting for {}",
                    check.describe()
                );
                if !pending.is_empty() {
                    message.push_str(&format!("; pending requests: {}", pending.join(", ")));
                }
                let generation = session.generation;
                return Err(ProtocolError::new(ErrorCode::Timeout, message)
                    .retryable(true)
                    .pending_requests(pending)
                    .with_context(Some(session_id), generation));
            }
            let remaining = deadline.saturating_duration_since(now);
            std::thread::sleep(poll.min(remaining));
        }
    }
}
