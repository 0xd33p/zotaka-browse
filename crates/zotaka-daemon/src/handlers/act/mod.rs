mod action;
mod event;
mod history;
mod navigate;
pub(crate) mod observe;
mod upload;

use std::sync::Mutex;
use std::time::Instant;

use zotaka_protocol::{
    ActParams, ActResult, ActionRequest, ErrorCode, NavigationTarget, ProtocolError, Request,
    Response,
};

use crate::daemon::{Daemon, lock_session, parse_params};
use crate::handlers::PageErrors;
use crate::session::Session;

use event::push_action_event;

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
                if created && error.code != ErrorCode::NeedsHuman {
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
            let started = Instant::now();
            let op = action.op.clone();
            let reference = action.reference.clone();
            if matches!(op.as_str(), "navigate" | "back" | "forward" | "reload") {
                let outcome = match op.as_str() {
                    "back" => history::apply_back(self, session_id, &mut session, &mut errors),
                    "forward" => {
                        history::apply_forward(self, session_id, &mut session, &mut errors)
                    }
                    "reload" => history::apply_reload(self, session_id, &mut session, &mut errors),
                    _ => navigate::apply_navigate(
                        self,
                        session_id,
                        &mut session,
                        action,
                        &mut errors,
                    ),
                };
                match outcome {
                    Ok(()) => {
                        executed = true;
                        session.activity.touch();
                        let settled_now = session
                            .activity
                            .settle(self.config.settle_quiet, self.config.settle_timeout);
                        settled = settled_now.0;
                        pending = settled_now.1;
                        push_action_event(
                            &mut session,
                            &op,
                            &reference,
                            None,
                            &[],
                            &Ok(()),
                            started,
                        );
                    }
                    Err(error) => {
                        push_action_event(
                            &mut session,
                            &op,
                            &reference,
                            None,
                            &[],
                            &Err(error.clone()),
                            started,
                        );
                        failure = Some(error);
                        break;
                    }
                }
                continue;
            }
            match action::apply_action(self, session_id, &mut session, action, &mut errors) {
                Ok(outcome) => {
                    executed = true;
                    let target = outcome.target;
                    let files = outcome.files;
                    let navigation = if let Some(navigation) = outcome.navigation {
                        Some(navigation)
                    } else if outcome.reload && !session.url.is_empty() {
                        Some(NavigationTarget::get(session.url.clone()))
                    } else {
                        None
                    };
                    let step = match navigation {
                        Some(target) => navigate::apply_navigation(
                            self,
                            session_id,
                            &mut session,
                            target,
                            &mut errors,
                        ),
                        None => Ok(()),
                    };
                    match step {
                        Ok(()) => {
                            session.activity.touch();
                            let settled_now = session
                                .activity
                                .settle(self.config.settle_quiet, self.config.settle_timeout);
                            settled = settled_now.0;
                            pending = settled_now.1;
                            push_action_event(
                                &mut session,
                                &op,
                                &reference,
                                target,
                                &files,
                                &Ok(()),
                                started,
                            );
                        }
                        Err(error) => {
                            push_action_event(
                                &mut session,
                                &op,
                                &reference,
                                target,
                                &files,
                                &Err(error.clone()),
                                started,
                            );
                            failure = Some(error);
                            break;
                        }
                    }
                }
                Err(error) => {
                    push_action_event(
                        &mut session,
                        &op,
                        &reference,
                        None,
                        &[],
                        &Err(error.clone()),
                        started,
                    );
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
