use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::thread::{self, JoinHandle};

use zotaka_core::Page;
use zotaka_js::{
    FetchedResource, NavigateOutcome, PageRuntime, ScriptSettings, SnapshotOutcome, Watchdog,
};
use zotaka_protocol::{ProtocolError, SnapshotOptions};

pub enum ActorCommand {
    Init,
    Navigate {
        page: usize,
        url: String,
        body: Vec<u8>,
        settings: ScriptSettings,
    },
    Snapshot {
        page: usize,
        options: SnapshotOptions,
    },
    OpenPage,
    Shutdown,
}

pub enum ActorEvent {
    Fetch {
        url: String,
        headers: Vec<(String, String)>,
        reply: SyncSender<Result<FetchedResource, String>>,
    },
    Ready {
        page_create_us: u32,
        snapshot_loaded: bool,
    },
    Navigated {
        result: Result<NavigateOutcome, ProtocolError>,
    },
    Snapshotted {
        result: Result<SnapshotOutcome, ProtocolError>,
    },
    PageOpened {
        tabs: u32,
        page_create_us: u32,
        snapshot_loaded: bool,
    },
    Failed(String),
    Stopped,
}

pub struct ActorHandle {
    pub commands: Sender<ActorCommand>,
    pub events: Receiver<ActorEvent>,
}

pub fn spawn(watchdog: Arc<dyn Watchdog>) -> Result<(ActorHandle, JoinHandle<()>), String> {
    let (command_sender, command_receiver) = channel::<ActorCommand>();
    let (event_sender, event_receiver) = channel::<ActorEvent>();
    let handle = thread::Builder::new()
        .name("zotaka-isolate".to_owned())
        .spawn(move || {
            let _ = crate::sandbox::confine_thread();
            run(command_receiver, event_sender, watchdog);
        })
        .map_err(|error| format!("failed to spawn isolate thread: {error}"))?;
    Ok((
        ActorHandle {
            commands: command_sender,
            events: event_receiver,
        },
        handle,
    ))
}

fn run(commands: Receiver<ActorCommand>, events: Sender<ActorEvent>, watchdog: Arc<dyn Watchdog>) {
    let mut pages: Vec<PageRuntime> = Vec::new();
    while let Ok(command) = commands.recv() {
        match command {
            ActorCommand::Init => match create_page(watchdog.clone()) {
                Ok((runtime, create_us)) => {
                    let snapshot_loaded = runtime.snapshot_loaded();
                    pages.push(runtime);
                    let _ = events.send(ActorEvent::Ready {
                        page_create_us: create_us,
                        snapshot_loaded,
                    });
                }
                Err(error) => {
                    let _ = events.send(ActorEvent::Failed(error));
                }
            },
            ActorCommand::Navigate {
                page,
                url,
                body,
                settings,
            } => {
                let result = match pages.get_mut(page) {
                    Some(runtime) => {
                        let mut fetch = |target: &str, headers: &[(String, String)]| {
                            let (reply_sender, reply_receiver) = sync_channel(1);
                            let sent = events.send(ActorEvent::Fetch {
                                url: target.to_owned(),
                                headers: headers.to_vec(),
                                reply: reply_sender,
                            });
                            if sent.is_err() {
                                return Err("worker event channel closed".to_owned());
                            }
                            reply_receiver
                                .recv()
                                .unwrap_or_else(|_| Err("worker fetch channel closed".to_owned()))
                        };
                        runtime.load_and_run(&url, &body, settings, &mut fetch)
                    }
                    None => Err(ProtocolError::new(
                        zotaka_protocol::ErrorCode::Internal,
                        format!("unknown page index: {page}"),
                    )),
                };
                let _ = events.send(ActorEvent::Navigated { result });
            }
            ActorCommand::Snapshot { page, options } => {
                let result = match pages.get_mut(page) {
                    Some(runtime) => {
                        let mut fetch = |target: &str, headers: &[(String, String)]| {
                            let (reply_sender, reply_receiver) = sync_channel(1);
                            let sent = events.send(ActorEvent::Fetch {
                                url: target.to_owned(),
                                headers: headers.to_vec(),
                                reply: reply_sender,
                            });
                            if sent.is_err() {
                                return Err("worker event channel closed".to_owned());
                            }
                            reply_receiver
                                .recv()
                                .unwrap_or_else(|_| Err("worker fetch channel closed".to_owned()))
                        };
                        runtime.snapshot_with_fetch(&options, &mut fetch)
                    }
                    None => Err(ProtocolError::new(
                        zotaka_protocol::ErrorCode::Internal,
                        format!("unknown page index: {page}"),
                    )),
                };
                let _ = events.send(ActorEvent::Snapshotted { result });
            }
            ActorCommand::OpenPage => match create_page(watchdog.clone()) {
                Ok((runtime, create_us)) => {
                    let snapshot_loaded = runtime.snapshot_loaded();
                    pages.push(runtime);
                    let _ = events.send(ActorEvent::PageOpened {
                        tabs: pages.len() as u32,
                        page_create_us: create_us,
                        snapshot_loaded,
                    });
                }
                Err(error) => {
                    let _ = events.send(ActorEvent::Failed(error));
                }
            },
            ActorCommand::Shutdown => {
                pages.clear();
                let _ = events.send(ActorEvent::Stopped);
                break;
            }
        }
    }
}

fn create_page(watchdog: Arc<dyn Watchdog>) -> Result<(PageRuntime, u32), String> {
    let mut runtime = PageRuntime::new(Page::new(), watchdog);
    let create_us = runtime
        .prepare()
        .map_err(|error| format!("failed to create isolate for page: {error}"))?;
    Ok((runtime, create_us))
}
