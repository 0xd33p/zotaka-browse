use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::client::Client;
use crate::frame::FrameSlot;
use crate::model::{SessionSummary, WatchStatus, WatchView};

pub const SESSION_POLL: Duration = Duration::from_millis(500);
pub const WATCH_POLL: Duration = Duration::from_millis(200);
pub(super) const TICK: Duration = Duration::from_millis(25);

#[derive(Default)]
pub struct SharedState {
    sessions: Mutex<Vec<SessionSummary>>,
    daemon_error: Mutex<Option<String>>,
    watch: Mutex<WatchView>,
}

impl SharedState {
    pub fn sessions(&self) -> Vec<SessionSummary> {
        lock(&self.sessions).clone()
    }

    pub fn daemon_error(&self) -> Option<String> {
        lock(&self.daemon_error).clone()
    }

    pub fn watch(&self) -> WatchView {
        lock(&self.watch).clone()
    }
}

pub struct Watcher {
    shared: Arc<SharedState>,
    frames: Arc<FrameSlot>,
    selection: Arc<Mutex<Option<String>>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Watcher {
    pub fn spawn(socket_path: PathBuf, initial: Option<String>) -> Self {
        let shared = Arc::new(SharedState::default());
        let frames = Arc::new(FrameSlot::new());
        let selection = Arc::new(Mutex::new(initial.clone()));
        let stop = Arc::new(AtomicBool::new(false));
        reset_view(&shared, initial);
        let worker_shared = Arc::clone(&shared);
        let worker_frames = Arc::clone(&frames);
        let worker_selection = Arc::clone(&selection);
        let worker_stop = Arc::clone(&stop);
        let socket = socket_path.to_path_buf();
        let handle = thread::Builder::new()
            .name("zotaka-watch".to_owned())
            .spawn(move || {
                poller::run_loop(
                    Client::new(socket),
                    worker_shared,
                    worker_frames,
                    worker_selection,
                    worker_stop,
                );
            })
            .expect("spawn watcher thread");
        Self {
            shared,
            frames,
            selection,
            stop,
            handle: Some(handle),
        }
    }

    pub fn select(&self, session: Option<String>) {
        *lock(&self.selection) = session.clone();
        self.frames.clear();
        reset_view(&self.shared, session);
    }

    pub fn shared(&self) -> &Arc<SharedState> {
        &self.shared
    }

    pub fn frames(&self) -> &Arc<FrameSlot> {
        &self.frames
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop();
    }
}

fn reset_view(shared: &SharedState, session: Option<String>) {
    let status = if session.is_some() {
        WatchStatus::Connecting
    } else {
        WatchStatus::Idle
    };
    *lock(&shared.watch) = WatchView {
        session,
        status,
        ..Default::default()
    };
}

mod poller;

pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
