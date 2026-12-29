mod action;
mod navigate;
mod observe;

use std::sync::Mutex;

use serde_json::json;
use zotaka_protocol::{
    ActParams, ActResult, ActionRequest, ErrorCode, PageError, ProtocolError, Request, Response,
};

use crate::daemon::{Daemon, lock_session, parse_params};
use crate::session::Session;

pub(crate) struct PageErrors {
    accumulated: Vec<PageError>,
    current: Vec<PageError>,
}

impl PageErrors {
    fn new() -> Self {
        Self {
            accumulated: Vec::new(),
            current: Vec::new(),
        }
    }

    pub(crate) fn same_document(&mut self, errors: Vec<PageError>) {
        self.current = errors;
    }

    pub(crate) fn navigated(&mut self, errors: Vec<PageError>) {
        let previous = std::mem::take(&mut self.current);
        self.accumulated.extend(previous);
        self.current = errors;
    }

    pub(crate) fn take_all(&mut self) -> Vec<PageError> {
        let mut all = std::mem::take(&mut self.accumulated);
        all.append(&mut self.current);
        all
    }
}

impl Daemon {
    pub fn handle_act(&self, request: Request) -> Response {
        let session_context = request.session.clone();
        let params: ActParams = match parse_params(&request.params, "act") {
            Ok(params) => params,
            Err(error) => {
                return Response::failure(error.with_context(session_context.as_deref(), 0));
            }
        };
        if params.ops.is_empty() {
            return Response::failure(
                ProtocolError::new(
                    ErrorCode::MalformedRequest,
                    "act requires at least one operation",
                )
                .with_context(session_context.as_deref(), 0),
            );
        }
        let (session_id, session_arc, created) = match request.session {
            Some(id) => match self.session_arc(&id) {
                Some(existing) => (id, existing, false),
                None => {
                    return Response::failure(
                        ProtocolError::new(ErrorCode::NotFound, format!("unknown session: {id}"))
                            .session(id),
                    );
                }
            },
            None => {
                let (id, arc) = self.create_session();
                (id, arc, true)
            }
        };
        let outcome = self.apply_act(&session_id, &session_arc, params.ops);
        match outcome {
            Ok(result) => Response::success(&result),
            Err(error) => {
                if created {
                    self.close_session_by_id(&session_id);
                }
                Response::failure(error)
            }
        }
    }

    fn apply_act(
        &self,
        session_id: &str,
        session_arc: &Mutex<Session>,
        ops: Vec<ActionRequest>,
    ) -> Result<ActResult, ProtocolError> {
        let mut session = lock_session(session_arc);
        session.touch();
        let mut errors = PageErrors::new();
        let mut settled = true;
        let mut pending = Vec::new();
        let mut executed = false;
        let mut failure: Option<ProtocolError> = None;

        for action in ops {
            match apply_action_step(self, session_id, &mut session, action, &mut errors) {
                Ok(outcome) => {
                    executed = true;
                    let navigation = if let Some(target) = outcome.navigation {
                        Some(target)
                    } else if outcome.reload && !session.url.is_empty() {
                        Some(session.url.clone())
                    } else {
                        None
                    };
                    if let Some(target) = navigation {
                        let navigate_action = ActionRequest {
                            op: "navigate".to_owned(),
                            reference: None,
                            args: json!({ "url": target }),
                        };
                        if let Err(error) = navigate::apply_navigate(
                            self,
                            session_id,
                            &mut session,
                            navigate_action,
                            &mut errors,
                        ) {
                            failure = Some(error);
                            break;
                        }
                    }
                    session.activity.touch();
                    let settled_now = session
                        .activity
                        .settle(self.config.settle_quiet, self.config.settle_timeout);
                    settled = settled_now.0;
                    pending = settled_now.1;
                }
                Err(error) => {
                    failure = Some(error);
                    break;
                }
            }
        }

        if failure
            .as_ref()
            .is_some_and(|error| error.code == ErrorCode::WorkerCrashed)
        {
            return Err(failure.expect("checked failure"));
        }

        let observed = observe::observe_state(
            self,
            session_id,
            &mut session,
            &mut errors,
            executed,
            settled,
            pending,
        );
        let result = match observed {
            Ok(result) => result,
            Err(error) => {
                if let Some(failure) = failure {
                    return Err(with_error_context(failure, session_id, session.generation));
                }
                return Err(with_error_context(error, session_id, session.generation));
            }
        };
        match failure {
            None => Ok(result),
            Some(error) => {
                let error = with_error_context(error, session_id, result.generation);
                Err(error.state(result))
            }
        }
    }
}

fn with_error_context(error: ProtocolError, session_id: &str, generation: u64) -> ProtocolError {
    if error.session.is_some() {
        error
    } else {
        error.with_context(Some(session_id), generation)
    }
}

fn apply_action_step(
    daemon: &Daemon,
    session_id: &str,
    session: &mut Session,
    action: ActionRequest,
    errors: &mut PageErrors,
) -> Result<action::ActionOutcome, ProtocolError> {
    if action.op == "navigate" {
        navigate::apply_navigate(daemon, session_id, session, action, errors)?;
        return Ok(action::ActionOutcome {
            navigation: None,
            reload: false,
        });
    }
    action::apply_action(daemon, session_id, session, action, errors)
}
