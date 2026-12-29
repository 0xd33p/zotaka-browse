use std::sync::Arc;
use std::thread::JoinHandle;

use zotaka_js::{FetchedResource, Watchdog, startup_snapshot_bytes};
use zotaka_protocol::{ErrorCode, WorkerRequest, WorkerResponse, WorkerStatus};

use crate::actor::{self, ActorCommand, ActorEvent, ActorHandle};
use crate::watchdog::WatchdogHandle;

mod handlers;

pub type FetchCallback<'a> =
    &'a mut dyn FnMut(&str, &[(String, String)]) -> Result<FetchedResource, String>;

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
        let mut no_fetch = |_: &str, _: &[(String, String)]| -> Result<FetchedResource, String> {
            Err("fetch requested during worker initialization".to_owned())
        };
        self.actor
            .commands
            .send(ActorCommand::Init)
            .map_err(|_| "isolate thread unavailable".to_owned())?;
        match self.wait_event(&mut no_fetch) {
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

    fn wait_event(&mut self, fetch: FetchCallback) -> ActorEvent {
        loop {
            match self.actor.events.recv() {
                Ok(ActorEvent::Fetch {
                    url,
                    headers,
                    reply,
                }) => {
                    let result = fetch(&url, &headers);
                    let _ = reply.send(result);
                }
                Ok(event) => return event,
                Err(_) => return ActorEvent::Failed("isolate thread stopped".to_owned()),
            }
        }
    }

    pub fn handle(&mut self, request: WorkerRequest, fetch: FetchCallback) -> WorkerResponse {
        match request {
            WorkerRequest::Navigate {
                url,
                body,
                script_timeout_ms,
                heap_max_bytes,
            } => self.navigate(&url, &body, script_timeout_ms, heap_max_bytes, fetch),
            WorkerRequest::Snapshot { options } => self.snapshot(&options, fetch),
            WorkerRequest::OpenPage => self.open_page(fetch),
            WorkerRequest::Status => WorkerResponse::Status(WorkerStatus {
                tabs: self.pages as u32,
                isolate_slots: self.pages as u32,
                threads: self.threads,
                page_create_us: self.page_create_us,
            }),
            WorkerRequest::FetchResult { .. } => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message: "unexpected fetch result outside a navigate request".to_owned(),
            },
            WorkerRequest::Shutdown => {
                self.shutdown();
                WorkerResponse::Bye
            }
        }
    }

    fn shutdown(&mut self) {
        let _ = self.actor.commands.send(ActorCommand::Shutdown);
        let mut no_fetch = |_: &str, _: &[(String, String)]| -> Result<FetchedResource, String> {
            Err("fetch requested during shutdown".to_owned())
        };
        let _ = self.wait_event(&mut no_fetch);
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
