use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::de::DeserializeOwned;
use serde_json::Value;
use zotaka_protocol::verbs;
use zotaka_protocol::{
    ActParams, ActResult, ActionRequest, ErrorCode, ProtocolError, Request, Response,
    SnapshotOptions, SnapshotResult,
};

use crate::fetch;
use crate::session::Session;

pub struct DispatchOutcome {
    pub response: Response,
    pub shutdown: bool,
}

pub struct Daemon {
    socket_path: PathBuf,
    sessions: Mutex<HashMap<String, Arc<Mutex<Session>>>>,
    next_session: AtomicU64,
    shutdown: AtomicBool,
}

impl Daemon {
    pub fn new(socket_path: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            socket_path,
            sessions: Mutex::new(HashMap::new()),
            next_session: AtomicU64::new(0),
            shutdown: AtomicBool::new(false),
        })
    }

    pub fn shutdown_requested(&self) -> bool {
        self.shutdown.load(Ordering::SeqCst)
    }

    pub fn request_shutdown(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
        let _ = std::os::unix::net::UnixStream::connect(&self.socket_path);
    }

    pub fn dispatch(&self, request: Request) -> DispatchOutcome {
        match request.verb.as_str() {
            verbs::SNAPSHOT => DispatchOutcome {
                response: self.handle_snapshot(request),
                shutdown: false,
            },
            verbs::ACT => DispatchOutcome {
                response: self.handle_act(request),
                shutdown: false,
            },
            verbs::WAIT | verbs::OBSERVE | verbs::READ => DispatchOutcome {
                response: Response::failure(
                    ProtocolError::new(
                        ErrorCode::Unsupported,
                        format!("verb is not implemented yet: {}", request.verb),
                    )
                    .with_context(request.session.as_deref(), 0),
                ),
                shutdown: false,
            },
            verbs::DAEMON_STOP => DispatchOutcome {
                response: Response::success(&serde_json::json!({ "stopped": true })),
                shutdown: true,
            },
            other => DispatchOutcome {
                response: Response::failure(
                    ProtocolError::new(ErrorCode::UnknownVerb, format!("unknown verb: {other}"))
                        .with_context(request.session.as_deref(), 0),
                ),
                shutdown: false,
            },
        }
    }

    fn handle_snapshot(&self, request: Request) -> Response {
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
        let session_arc = self.lock_sessions().get(&session_id).cloned();
        let Some(session_arc) = session_arc else {
            return Response::failure(
                ProtocolError::new(
                    ErrorCode::NotFound,
                    format!("unknown session: {session_id}"),
                )
                .session(session_id),
            );
        };
        let mut session = lock_session(&session_arc);
        let generation = session.generation();
        match session.snapshot(&options) {
            Ok(snapshot) => Response::success(&SnapshotResult {
                session: session_id,
                url: snapshot.url,
                title: snapshot.title,
                generation: snapshot.generation,
                snapshot: snapshot.text,
            }),
            Err(error) => Response::failure(error.with_context(Some(&session_id), generation)),
        }
    }

    fn handle_act(&self, request: Request) -> Response {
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
            Some(id) => {
                let existing = self.lock_sessions().get(&id).cloned();
                let Some(existing) = existing else {
                    return Response::failure(
                        ProtocolError::new(ErrorCode::NotFound, format!("unknown session: {id}"))
                            .session(id),
                    );
                };
                (id, existing, false)
            }
            None => self.create_session(),
        };
        let mut session = lock_session(&session_arc);
        for action in params.ops {
            if let Err(error) = apply_action(&mut session, action) {
                let generation = session.generation();
                drop(session);
                if created {
                    self.lock_sessions().remove(&session_id);
                }
                return Response::failure(error.with_context(Some(&session_id), generation));
            }
        }
        let generation = session.generation();
        let url = session.url();
        let title = session.title();
        drop(session);
        Response::success(&ActResult {
            session: session_id,
            url,
            title,
            generation,
            delta: Value::Null,
            settled: true,
            pending_requests: Vec::new(),
            page_errors: Vec::new(),
        })
    }

    fn create_session(&self) -> (String, Arc<Mutex<Session>>, bool) {
        let number = self.next_session.fetch_add(1, Ordering::SeqCst) + 1;
        let id = format!("s{number}");
        let session = Arc::new(Mutex::new(Session::new()));
        self.lock_sessions()
            .insert(id.clone(), Arc::clone(&session));
        (id, session, true)
    }

    fn lock_sessions(&self) -> MutexGuard<'_, HashMap<String, Arc<Mutex<Session>>>> {
        self.sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn lock_session(session: &Mutex<Session>) -> MutexGuard<'_, Session> {
    session
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn apply_action(session: &mut Session, action: ActionRequest) -> Result<(), ProtocolError> {
    match action.op.as_str() {
        "navigate" => {
            let url = action
                .args
                .get("url")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| {
                    ProtocolError::new(ErrorCode::MalformedRequest, "navigate requires args.url")
                })?;
            let fetched = fetch::fetch(url)?;
            session.navigate(&fetched.url, &fetched.body)
        }
        other => Err(ProtocolError::new(
            ErrorCode::Unsupported,
            format!("action is not supported yet: {other}"),
        )),
    }
}

fn parse_snapshot_options(params: &Value) -> Result<SnapshotOptions, ProtocolError> {
    if params.is_null() {
        return Ok(SnapshotOptions::default());
    }
    parse_params(params, "snapshot options")
}

fn parse_params<T: DeserializeOwned>(params: &Value, label: &str) -> Result<T, ProtocolError> {
    serde_json::from_value(params.clone()).map_err(|error| {
        ProtocolError::new(
            ErrorCode::MalformedRequest,
            format!("invalid {label}: {error}"),
        )
    })
}
