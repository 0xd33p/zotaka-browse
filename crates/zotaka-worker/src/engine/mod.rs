use std::sync::Arc;
use std::thread::JoinHandle;

use zotaka_js::{FetchOutcome, ScriptSettings, Watchdog, startup_snapshot_bytes};
use zotaka_protocol::{
    ErrorCode, SessionOp, SessionReply, WorkerRequest, WorkerResponse, WorkerStatus,
};

use crate::actor::{self, ActorCommand, ActorEvent, ActorHandle};
use crate::watchdog::WatchdogHandle;

mod handlers;
mod page_verbs;

pub enum BridgeRequest {
    Fetch {
        url: String,
        headers: Vec<(String, String)>,
        kind: String,
        defer: bool,
    },
    Session(SessionOp),
}

pub enum BridgeReply {
    Fetch(FetchOutcome),
    Session(SessionReply),
}

pub type BridgeCallback<'a> = &'a mut dyn FnMut(BridgeRequest) -> BridgeReply;

pub struct WorkerEngine {
    actor: ActorHandle,
    watchdog: Arc<WatchdogHandle>,
    actor_thread: Option<JoinHandle<()>>,
    watchdog_thread: Option<JoinHandle<()>>,
    pages: usize,
    active: usize,
    threads: u32,
    page_create_us: Option<u32>,
    snapshot_loaded: bool,
}

impl WorkerEngine {
    pub fn spawn() -> Result<Self, String> {
        let (watchdog, watchdog_thread) = WatchdogHandle::start()?;
        let watchdog_trait: Arc<dyn Watchdog> = watchdog.clone();
        let (actor, actor_thread) = actor::spawn(watchdog_trait)?;
        let mut engine = Self {
            actor,
            watchdog,
            actor_thread: Some(actor_thread),
            watchdog_thread: Some(watchdog_thread),
            pages: 0,
            active: 0,
            threads: 0,
            page_create_us: None,
            snapshot_loaded: false,
        };
        engine.init()?;
        Ok(engine)
    }

    pub fn snapshot_loaded(&self) -> bool {
        self.snapshot_loaded
    }

    pub fn page_create_us(&self) -> u32 {
        self.page_create_us.unwrap_or(0)
    }

    pub fn snapshot_bytes(&self) -> u64 {
        startup_snapshot_bytes() as u64
    }

    pub fn set_threads(&mut self, threads: u32) {
        self.threads = threads;
    }

    fn init(&mut self) -> Result<(), String> {
        let mut no_bridge = |request: BridgeRequest| -> BridgeReply {
            match request {
                BridgeRequest::Fetch { .. } => BridgeReply::Fetch(FetchOutcome::Failed(
                    "fetch requested during worker initialization".to_owned(),
                )),
                BridgeRequest::Session(_) => BridgeReply::Session(SessionReply::Error(
                    "session requested during worker initialization".to_owned(),
                )),
            }
        };
        self.actor
            .commands
            .send(ActorCommand::Init)
            .map_err(|_| "isolate thread unavailable".to_owned())?;
        match self.wait_event(&mut no_bridge) {
            ActorEvent::Ready {
                page_create_us,
                snapshot_loaded,
            } => {
                self.pages = 1;
                self.active = 0;
                self.page_create_us = Some(page_create_us);
                self.snapshot_loaded = snapshot_loaded;
                Ok(())
            }
            ActorEvent::Failed(error) => Err(error),
            _ => Err("unexpected isolate response during initialization".to_owned()),
        }
    }

    fn send_command(&self, command: ActorCommand) -> bool {
        self.actor.commands.send(command).is_ok()
    }

    fn wait_event(&mut self, bridge: BridgeCallback) -> ActorEvent {
        loop {
            match self.actor.events.recv() {
                Ok(ActorEvent::Fetch {
                    url,
                    headers,
                    kind,
                    defer,
                    reply,
                }) => {
                    let result = match bridge(BridgeRequest::Fetch {
                        url,
                        headers,
                        kind,
                        defer,
                    }) {
                        BridgeReply::Fetch(result) => result,
                        BridgeReply::Session(_) => {
                            FetchOutcome::Failed("unexpected session reply during fetch".to_owned())
                        }
                    };
                    let _ = reply.send(result);
                }
                Ok(ActorEvent::Session { op, reply }) => {
                    let reply_value = match bridge(BridgeRequest::Session(op)) {
                        BridgeReply::Session(reply) => reply,
                        BridgeReply::Fetch(_) => SessionReply::Error(
                            "unexpected fetch reply during session op".to_owned(),
                        ),
                    };
                    let _ = reply.send(reply_value);
                }
                Ok(event) => return event,
                Err(_) => return ActorEvent::Failed("isolate thread stopped".to_owned()),
            }
        }
    }

    pub fn handle(&mut self, request: WorkerRequest, bridge: BridgeCallback) -> WorkerResponse {
        match request {
            WorkerRequest::Navigate {
                url,
                body,
                content_type,
                script_timeout_ms,
                heap_max_bytes,
                ref_floor,
            } => self.navigate(
                &url,
                &body,
                content_type.as_deref(),
                ScriptSettings {
                    timeout_ms: script_timeout_ms,
                    heap_max_bytes,
                },
                ref_floor,
                bridge,
            ),
            WorkerRequest::Act {
                op,
                reference,
                args,
            } => self.act(&op, reference.as_deref(), &args, bridge),
            WorkerRequest::Snapshot { options } => self.snapshot(&options, bridge),
            WorkerRequest::WaitStep { check, deliveries } => {
                self.wait_step(&check, &deliveries, bridge)
            }
            WorkerRequest::Read { extract } => self.read(extract, bridge),
            WorkerRequest::Screenshot {
                annotate,
                highlight_ref,
            } => self.screenshot(annotate, highlight_ref.as_deref(), bridge),
            WorkerRequest::OpenPage => self.open_page(bridge),
            WorkerRequest::Status => WorkerResponse::Status(WorkerStatus {
                tabs: self.pages as u32,
                isolate_slots: self.pages as u32,
                threads: self.threads,
                page_create_us: self.page_create_us,
            }),
            WorkerRequest::FetchResult { .. } | WorkerRequest::SessionResult { .. } => {
                WorkerResponse::Error {
                    code: ErrorCode::Internal,
                    message: "unexpected bridge reply outside a worker request".to_owned(),
                }
            }
            WorkerRequest::Shutdown => {
                self.shutdown();
                WorkerResponse::Bye
            }
        }
    }

    fn shutdown(&mut self) {
        let _ = self.actor.commands.send(ActorCommand::Shutdown);
        let mut no_bridge = |request: BridgeRequest| -> BridgeReply {
            match request {
                BridgeRequest::Fetch { .. } => BridgeReply::Fetch(FetchOutcome::Failed(
                    "fetch requested during shutdown".to_owned(),
                )),
                BridgeRequest::Session(_) => BridgeReply::Session(SessionReply::Error(
                    "session requested during shutdown".to_owned(),
                )),
            }
        };
        let _ = self.wait_event(&mut no_bridge);
        self.watchdog.stop();
        if let Some(handle) = self.actor_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.watchdog_thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for WorkerEngine {
    fn drop(&mut self) {
        if self.actor_thread.is_some() || self.watchdog_thread.is_some() {
            self.shutdown();
        }
    }
}
