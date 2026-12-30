use std::sync::Arc;
use std::sync::mpsc::{Sender, sync_channel};

use zotaka_core::Page;
use zotaka_js::{FetchOutcome, PageRuntime, Watchdog, WebRequest};
use zotaka_protocol::{SessionOp, SessionReply};

use super::ActorEvent;

pub(super) fn subresource_fetch(
    events: Sender<ActorEvent>,
) -> impl FnMut(WebRequest) -> FetchOutcome {
    move |request: WebRequest| {
        let (reply_sender, reply_receiver) = sync_channel(1);
        let sent = events.send(ActorEvent::Fetch {
            request,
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

pub(super) fn session_bridge(events: Sender<ActorEvent>) -> impl FnMut(SessionOp) -> SessionReply {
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

pub(super) fn create_page(watchdog: Arc<dyn Watchdog>) -> Result<(PageRuntime, u32), String> {
    let mut runtime = PageRuntime::new(Page::new(), watchdog);
    let create_us = runtime
        .prepare()
        .map_err(|error| format!("failed to create isolate for page: {error}"))?;
    Ok((runtime, create_us))
}
