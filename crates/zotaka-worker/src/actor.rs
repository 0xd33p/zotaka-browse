use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::thread::{self, JoinHandle};

use zotaka_core::Page;
use zotaka_js::{
    ActOutcome, FetchOutcome, NavigateOutcome, PageRuntime, ReadOutcome, ScriptSettings,
    SnapshotOutcome, WaitStepOutcome, Watchdog,
};
use zotaka_protocol::{
    FetchDelivery, ProtocolError, ReadExtract, SessionOp, SessionReply, SnapshotOptions, WaitCheck,
};

pub enum ActorCommand {
    Init,
    Navigate {
        page: usize,
        url: String,
        body: Vec<u8>,
        settings: ScriptSettings,
        ref_floor: u64,
    },
    Act {
        page: usize,
        op: String,
        reference: Option<String>,
        args: String,
    },
    Snapshot {
        page: usize,
        options: SnapshotOptions,
    },
    WaitStep {
        page: usize,
        check: WaitCheck,
        deliveries: Vec<FetchDelivery>,
    },
    Read {
        page: usize,
        extract: ReadExtract,
    },
    OpenPage,
    Shutdown,
}

pub enum ActorEvent {
    Fetch {
        url: String,
        headers: Vec<(String, String)>,
        kind: String,
        defer: bool,
        reply: SyncSender<FetchOutcome>,
    },
    Session {
        op: SessionOp,
        reply: SyncSender<SessionReply>,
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
    Acted {
        result: Result<ActOutcome, ProtocolError>,
    },
    WaitStepped {
        result: Result<WaitStepOutcome, ProtocolError>,
    },
    Read {
        result: Result<ReadOutcome, ProtocolError>,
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
                ref_floor,
            } => {
                let result = match pages.get_mut(page) {
                    Some(runtime) => {
                        let mut fetch = subresource_fetch(events.clone());
                        let mut session = session_bridge(events.clone());
                        runtime.load_and_run_seeded_with_session(
                            &url,
                            &body,
                            settings,
                            ref_floor,
                            &mut fetch,
                            &mut session,
                        )
                    }
                    None => Err(ProtocolError::new(
                        zotaka_protocol::ErrorCode::Internal,
                        format!("unknown page index: {page}"),
                    )),
                };
                let _ = events.send(ActorEvent::Navigated { result });
            }
            ActorCommand::Act {
                page,
                op,
                reference,
                args,
            } => {
                let result = match pages.get_mut(page) {
                    Some(runtime) => {
                        let mut fetch = subresource_fetch(events.clone());
                        let mut session = session_bridge(events.clone());
                        runtime.act(&op, reference.as_deref(), &args, &mut fetch, &mut session)
                    }
                    None => Err(ProtocolError::new(
                        zotaka_protocol::ErrorCode::Internal,
                        format!("unknown page index: {page}"),
                    )),
                };
                let _ = events.send(ActorEvent::Acted { result });
            }
            ActorCommand::Snapshot { page, options } => {
                let result = match pages.get_mut(page) {
                    Some(runtime) => {
                        let mut fetch = subresource_fetch(events.clone());
                        let mut session = session_bridge(events.clone());
                        runtime.snapshot_with_session(&options, &mut fetch, &mut session)
                    }
                    None => Err(ProtocolError::new(
                        zotaka_protocol::ErrorCode::Internal,
                        format!("unknown page index: {page}"),
                    )),
                };
                let _ = events.send(ActorEvent::Snapshotted { result });
            }
            ActorCommand::WaitStep {
                page,
                check,
                deliveries,
            } => {
                let result = match pages.get_mut(page) {
                    Some(runtime) => {
                        let mut fetch = subresource_fetch(events.clone());
                        let mut session = session_bridge(events.clone());
                        runtime.wait_step(&check, &deliveries, &mut fetch, &mut session)
                    }
                    None => Err(ProtocolError::new(
                        zotaka_protocol::ErrorCode::Internal,
                        format!("unknown page index: {page}"),
                    )),
                };
                let _ = events.send(ActorEvent::WaitStepped { result });
            }
            ActorCommand::Read { page, extract } => {
                let result = match pages.get_mut(page) {
                    Some(runtime) => {
                        let mut fetch = subresource_fetch(events.clone());
                        let mut session = session_bridge(events.clone());
                        runtime.read(extract, &mut fetch, &mut session)
                    }
                    None => Err(ProtocolError::new(
                        zotaka_protocol::ErrorCode::Internal,
                        format!("unknown page index: {page}"),
                    )),
                };
                let _ = events.send(ActorEvent::Read { result });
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

fn subresource_fetch(
    events: Sender<ActorEvent>,
) -> impl FnMut(&str, &[(String, String)], &str, bool) -> FetchOutcome {
    move |target: &str, headers: &[(String, String)], kind: &str, defer: bool| {
        let (reply_sender, reply_receiver) = sync_channel(1);
        let sent = events.send(ActorEvent::Fetch {
            url: target.to_owned(),
            headers: headers.to_vec(),
            kind: kind.to_owned(),
            defer,
            reply: reply_sender,
        });
        if sent.is_err() {
            return FetchOutcome::Failed("worker event channel closed".to_owned());
        }
        reply_receiver
            .recv()
            .unwrap_or_else(|_| FetchOutcome::Failed("worker fetch channel closed".to_owned()))
    }
}

fn session_bridge(events: Sender<ActorEvent>) -> impl FnMut(SessionOp) -> SessionReply {
    move |op| {
        let (reply_sender, reply_receiver) = sync_channel(1);
        let sent = events.send(ActorEvent::Session {
            op,
            reply: reply_sender,
        });
        if sent.is_err() {
            return SessionReply::Error("worker event channel closed".to_owned());
        }
        reply_receiver
            .recv()
            .unwrap_or_else(|_| SessionReply::Error("worker session channel closed".to_owned()))
    }
}

fn create_page(watchdog: Arc<dyn Watchdog>) -> Result<(PageRuntime, u32), String> {
    let mut runtime = PageRuntime::new(Page::new(), watchdog);
    let create_us = runtime
        .prepare()
        .map_err(|error| format!("failed to create isolate for page: {error}"))?;
    Ok((runtime, create_us))
}
