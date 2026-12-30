mod bridge;
pub(crate) mod deferred;
pub mod delta;
pub(crate) mod history;
mod reap;
mod worker_ops;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

use serde::de::DeserializeOwned;
use serde_json::Value;
use zotaka_protocol::verbs;
use zotaka_protocol::{ErrorCode, ProtocolError, Request, Response, SnapshotOptions};

use crate::cgroup::CgroupRoot;
use crate::config::DaemonConfig;
use crate::metrics::Metrics;
use crate::posture::{self, Posture};
use crate::reaper;
use crate::session::Session;
use crate::state::SessionState;
use crate::worker::WorkerPool;

const MAX_WARNINGS: usize = 100;

pub struct DispatchOutcome {
    pub response: Response,
    pub shutdown: bool,
}

pub struct Daemon {
    pub(crate) socket_path: PathBuf,
    pub(crate) config: DaemonConfig,
    pub(crate) posture: Posture,
    pub(crate) cgroup_root: Option<CgroupRoot>,
    pub(crate) pool: WorkerPool,
    pub(crate) sessions: Mutex<HashMap<String, Arc<Mutex<Session>>>>,
    pub(crate) next_session: AtomicU64,
    pub(crate) shutdown: AtomicBool,
    pub(crate) metrics: Arc<Metrics>,
    pub(crate) warnings: Mutex<Vec<String>>,
    reaper: Mutex<Option<JoinHandle<()>>>,
}

impl Daemon {
    pub fn start(socket_path: PathBuf, config: DaemonConfig) -> Arc<Self> {
        let probe = posture::probe();
        let metrics = Arc::new(Metrics::default());
        let pool = WorkerPool::new(
            config.clone(),
            probe.cgroup_root.clone(),
            probe.posture.namespaces,
            Arc::clone(&metrics),
        );
        pool.prewarm();
        let daemon = Arc::new(Self {
            socket_path,
            config,
            posture: probe.posture,
            cgroup_root: probe.cgroup_root,
            pool,
            sessions: Mutex::new(HashMap::new()),
            next_session: AtomicU64::new(0),
            shutdown: AtomicBool::new(false),
            metrics,
            warnings: Mutex::new(Vec::new()),
            reaper: Mutex::new(None),
        });
        let handle = reaper::spawn(Arc::downgrade(&daemon));
        *lock(&daemon.reaper) = Some(handle);
        daemon
    }

    pub fn shutdown_requested(&self) -> bool {
        self.shutdown.load(Ordering::SeqCst)
    }

    pub fn request_shutdown(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
        let _ = std::os::unix::net::UnixStream::connect(&self.socket_path);
    }

    pub fn shutdown(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(handle) = lock(&self.reaper).take() {
            let _ = handle.join();
        }
        let sessions: Vec<(String, Arc<Mutex<Session>>)> = {
            let mut map = self.lock_sessions();
            map.drain().collect()
        };
        for (id, session) in sessions {
            let mut session = lock_session(&session);
            self.save_session_state(&mut session, &id);
            if let Some(mut worker) = session.worker.take() {
                worker.terminate();
            }
        }
        self.pool.shutdown();
    }

    pub(crate) fn warn(&self, message: String) {
        eprintln!("zotakad: warning: {message}");
        let mut warnings = lock(&self.warnings);
        warnings.push(message);
        if warnings.len() > MAX_WARNINGS {
            warnings.remove(0);
        }
    }

    pub(crate) fn warnings(&self) -> Vec<String> {
        lock(&self.warnings).clone()
    }

    pub(crate) fn save_session_state(&self, session: &mut Session, id: &str) {
        let Some(state_dir) = &self.config.state_dir else {
            return;
        };
        if let Err(error) = session.state.save(state_dir, id) {
            self.warn(format!("failed to save state for session {id}: {error}"));
        }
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
            verbs::WAIT => DispatchOutcome {
                response: self.handle_wait(request),
                shutdown: false,
            },
            verbs::OBSERVE => DispatchOutcome {
                response: self.handle_observe(request),
                shutdown: false,
            },
            verbs::READ => DispatchOutcome {
                response: self.handle_read(request),
                shutdown: false,
            },
            verbs::FIND => DispatchOutcome {
                response: self.handle_find(request),
                shutdown: false,
            },
            verbs::SCREENSHOT => DispatchOutcome {
                response: self.handle_screenshot(request),
                shutdown: false,
            },
            verbs::CONSOLE => DispatchOutcome {
                response: self.handle_console(request),
                shutdown: false,
            },
            verbs::NETWORK => DispatchOutcome {
                response: self.handle_network(request),
                shutdown: false,
            },
            verbs::DOWNLOAD => DispatchOutcome {
                response: self.handle_download(request),
                shutdown: false,
            },
            verbs::DAEMON_STATUS => DispatchOutcome {
                response: self.handle_daemon_status(),
                shutdown: false,
            },
            verbs::SESSION_STATUS => DispatchOutcome {
                response: self.handle_session_status(request),
                shutdown: false,
            },
            verbs::SESSION_CLOSE => DispatchOutcome {
                response: self.handle_session_close(request),
                shutdown: false,
            },
            verbs::PAGE_OPEN => DispatchOutcome {
                response: self.handle_page_open(request),
                shutdown: false,
            },
            verbs::COOKIES => DispatchOutcome {
                response: self.handle_cookies(request),
                shutdown: false,
            },
            verbs::STORAGE => DispatchOutcome {
                response: self.handle_storage(request),
                shutdown: false,
            },
            verbs::STATE_EXPORT => DispatchOutcome {
                response: self.handle_state_export(request),
                shutdown: false,
            },
            verbs::STATE_IMPORT => DispatchOutcome {
                response: self.handle_state_import(request),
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

    pub(crate) fn session_arc(&self, id: &str) -> Option<Arc<Mutex<Session>>> {
        self.lock_sessions().get(id).cloned()
    }

    pub(crate) fn require_session(
        &self,
        request: &Request,
        verb: &str,
    ) -> Result<(String, Arc<Mutex<Session>>), ProtocolError> {
        let Some(session_id) = request.session.clone() else {
            return Err(ProtocolError::new(
                ErrorCode::MalformedRequest,
                format!("{verb} requires a session id"),
            ));
        };
        match self.session_arc(&session_id) {
            Some(session) => Ok((session_id, session)),
            None => Err(ProtocolError::new(
                ErrorCode::NotFound,
                format!("unknown session: {session_id}"),
            )
            .session(session_id)),
        }
    }

    pub(crate) fn create_session(&self) -> (String, Arc<Mutex<Session>>) {
        let number = self.next_session.fetch_add(1, Ordering::SeqCst) + 1;
        let id = format!("s{number}");
        let mut session = Session::new(id.clone());
        if let Some(state_dir) = &self.config.state_dir {
            match SessionState::load(state_dir, &id) {
                Ok(Some(document)) => {
                    if let Err(error) = session.state.apply_document(&document) {
                        session.state = SessionState::default();
                        self.warn(format!("ignored state for session {id}: {error}"));
                    }
                }
                Ok(None) => {}
                Err(error) => self.warn(format!("ignored state for session {id}: {error}")),
            }
        }
        let session = Arc::new(Mutex::new(session));
        self.lock_sessions()
            .insert(id.clone(), Arc::clone(&session));
        self.metrics.sessions_created.fetch_add(1, Ordering::SeqCst);
        (id, session)
    }

    pub(crate) fn close_session_by_id(&self, id: &str) -> bool {
        let removed = self.lock_sessions().remove(id);
        let Some(session_arc) = removed else {
            return false;
        };
        let mut session = lock_session(&session_arc);
        self.save_session_state(&mut session, id);
        if let Some(mut worker) = session.worker.take() {
            worker.terminate();
        }
        true
    }

    pub(crate) fn lock_sessions(&self) -> MutexGuard<'_, HashMap<String, Arc<Mutex<Session>>>> {
        self.sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

pub fn lock_session(session: &Mutex<Session>) -> MutexGuard<'_, Session> {
    session
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn parse_snapshot_options(params: &Value) -> Result<SnapshotOptions, ProtocolError> {
    if params.is_null() {
        return Ok(SnapshotOptions::default());
    }
    let options: SnapshotOptions = parse_params(params, "snapshot options")?;
    if options.max_tokens == Some(0) {
        return Err(ProtocolError::new(
            ErrorCode::MalformedRequest,
            "maxTokens must be at least 1",
        ));
    }
    Ok(options)
}

pub fn parse_params<T: DeserializeOwned>(params: &Value, label: &str) -> Result<T, ProtocolError> {
    serde_json::from_value(params.clone()).map_err(|error| {
        ProtocolError::new(
            ErrorCode::MalformedRequest,
            format!("invalid {label}: {error}"),
        )
    })
}
