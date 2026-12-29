use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use zotaka_protocol::{ErrorCode, ObserveResult, ProtocolError};

use super::{SESSION_POLL, SharedState, TICK, WATCH_POLL, lock};
use crate::client::Client;
use crate::frame::{FrameSlot, decode_screenshot};
use crate::model::{Timeline, WatchStatus, WatchView};

struct Poller {
    client: Client,
    shared: Arc<SharedState>,
    frames: Arc<FrameSlot>,
    selection: Arc<Mutex<Option<String>>>,
    stop: Arc<AtomicBool>,
    active: Option<String>,
    need_full: bool,
    need_screenshot: bool,
    timeline: Timeline,
    view: WatchView,
}

impl Poller {
    fn selected(&self) -> Option<String> {
        lock(&self.selection).clone()
    }

    fn sync_selection(&mut self) {
        let selected = self.selected();
        if selected == self.active {
            return;
        }
        self.active = selected.clone();
        self.need_full = selected.is_some();
        self.need_screenshot = false;
        self.timeline.reset();
        let status = if selected.is_some() {
            WatchStatus::Connecting
        } else {
            WatchStatus::Idle
        };
        self.view = WatchView {
            session: selected,
            status,
            ..Default::default()
        };
        self.frames.clear();
        self.publish();
    }

    fn publish(&self) {
        *lock(&self.shared.watch) = self.view.clone();
    }

    fn poll_sessions(&self) {
        match self.client.daemon_status() {
            Ok(status) => {
                *lock(&self.shared.sessions) = status.sessions;
                *lock(&self.shared.daemon_error) = None;
            }
            Err(error) => {
                *lock(&self.shared.daemon_error) =
                    Some(format!("{}: {}", error.code, error.message));
            }
        }
    }

    fn poll_session(&mut self) {
        let Some(session) = self.active.clone() else {
            return;
        };
        if self.selected().as_deref() != Some(session.as_str()) {
            return;
        }
        let since = if self.need_full {
            0
        } else {
            self.view.revision
        };
        match self.client.observe(&session, since) {
            Ok(result) => self.apply_observe(&session, result),
            Err(error) => self.handle_observe_error(since, &error),
        }
    }

    fn apply_observe(&mut self, session: &str, result: ObserveResult) {
        if self.selected().as_deref() != Some(session) {
            return;
        }
        if self.need_full {
            self.timeline.reset();
        }
        self.timeline.apply_events(&result.events);
        let changed =
            self.need_full || result.revision != self.view.revision || !result.events.is_empty();
        self.need_full = false;
        self.view.session = Some(session.to_owned());
        self.view.status = WatchStatus::Live;
        self.view.url = result.url;
        self.view.title = result.title;
        self.view.generation = result.generation;
        self.view.revision = result.revision;
        self.view.timeline = self.timeline.clone();
        if changed {
            self.need_screenshot = true;
        }
        if self.need_screenshot {
            self.take_screenshot(session);
        }
        self.publish();
    }

    fn handle_observe_error(&mut self, since: u64, error: &ProtocolError) {
        if error.code == ErrorCode::NotFound && since > 0 {
            self.need_full = true;
            self.view.status = WatchStatus::Connecting;
        } else {
            self.view.status = WatchStatus::Error(format!("{}: {}", error.code, error.message));
        }
        self.publish();
    }

    fn take_screenshot(&mut self, session: &str) {
        let highlight = self.timeline.highlight_ref.clone();
        match self.client.screenshot(session, highlight.as_deref()) {
            Ok(result) => match decode_screenshot(&result) {
                Ok(frame) => {
                    if self.selected().as_deref() == Some(session) {
                        self.view.frame_revision = Some(frame.revision);
                        self.view.message = None;
                        self.need_screenshot = false;
                        self.frames.publish(frame);
                    }
                }
                Err(message) => {
                    self.view.message = Some(message);
                }
            },
            Err(error) => {
                self.view.message = Some(format!(
                    "screenshot failed: {}: {}",
                    error.code, error.message
                ));
            }
        }
    }
}

pub(super) fn run_loop(
    client: Client,
    shared: Arc<SharedState>,
    frames: Arc<FrameSlot>,
    selection: Arc<Mutex<Option<String>>>,
    stop: Arc<AtomicBool>,
) {
    let mut poller = Poller {
        client,
        shared,
        frames,
        selection,
        stop,
        active: None,
        need_full: false,
        need_screenshot: false,
        timeline: Timeline::default(),
        view: WatchView::default(),
    };
    let mut next_sessions = Instant::now();
    let mut next_watch = Instant::now();
    while !poller.stop.load(Ordering::SeqCst) {
        poller.sync_selection();
        let now = Instant::now();
        if now >= next_sessions {
            poller.poll_sessions();
            next_sessions = Instant::now() + SESSION_POLL;
        }
        if poller.active.is_some() && now >= next_watch {
            poller.poll_session();
            next_watch = Instant::now() + WATCH_POLL;
        }
        thread::sleep(TICK);
    }
}
