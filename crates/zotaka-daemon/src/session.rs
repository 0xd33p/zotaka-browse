use std::collections::VecDeque;
use std::time::{Duration, Instant};

use zotaka_protocol::{ConsoleMessage, DownloadRecord, HumanHelp, NetworkRequest, SessionEvent};

use crate::daemon::delta::TreeLines;
use crate::daemon::history::RevisionState;
use crate::diagnostics::{
    Diagnostics, NetworkCall, OBSERVE_EVENT_RETENTION, record_download_entry, record_network_call,
};
use crate::state::SessionState;
use crate::uploads::UploadRegistry;
use crate::worker::WorkerHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartKind {
    Warm,
    Cold,
}

impl StartKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Warm => "warm",
            Self::Cold => "cold",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PendingRequest {
    pub id: u64,
    pub url: String,
}

#[derive(Debug)]
pub struct NetworkActivity {
    pub in_flight: Vec<PendingRequest>,
    pub last_activity: Instant,
    next_id: u64,
}

impl Default for NetworkActivity {
    fn default() -> Self {
        Self {
            in_flight: Vec::new(),
            last_activity: Instant::now(),
            next_id: 0,
        }
    }
}

impl NetworkActivity {
    pub fn touch(&mut self) {
        self.last_activity = Instant::now();
    }

    pub fn begin(&mut self, url: &str) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.in_flight.push(PendingRequest {
            id,
            url: url.to_owned(),
        });
        self.touch();
        id
    }

    pub fn finish(&mut self, id: u64) {
        self.in_flight.retain(|request| request.id != id);
        self.touch();
    }

    pub fn pending_urls(&self) -> Vec<String> {
        self.in_flight
            .iter()
            .map(|request| request.url.clone())
            .collect()
    }

    pub fn settle(&mut self, quiet: Duration, timeout: Duration) -> (bool, Vec<String>) {
        let started = Instant::now();
        loop {
            let pending = self.pending_urls();
            let quiet_left = quiet.saturating_sub(self.last_activity.elapsed());
            if pending.is_empty() && quiet_left.is_zero() {
                return (true, Vec::new());
            }
            let remaining = timeout.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                return (false, pending);
            }
            let wait = if pending.is_empty() {
                quiet_left.min(remaining)
            } else {
                remaining.min(Duration::from_millis(10))
            };
            let wait = if wait.is_zero() {
                Duration::from_millis(1)
            } else {
                wait
            };
            std::thread::sleep(wait);
        }
    }
}

#[derive(Debug, Clone)]
pub struct PageBaseline {
    pub revision: u64,
    pub generation: u64,
    pub url: String,
    pub title: String,
    pub tree: TreeLines,
}

pub struct Session {
    pub id: String,
    pub worker: Option<WorkerHandle>,
    pub start: Option<StartKind>,
    pub start_ms: f64,
    pub generation: u64,
    pub tabs: u32,
    pub url: String,
    pub title: String,
    pub state: SessionState,
    pub uploads: UploadRegistry,
    pub disk_bytes: u64,
    pub last_activity: Instant,
    pub created_at: Instant,
    pub revision: u64,
    pub baseline: Option<PageBaseline>,
    pub revision_history: VecDeque<RevisionState>,
    pub ref_floor: u64,
    pub activity: NetworkActivity,
    pub diagnostics: Diagnostics,
    pub pending_events: Vec<SessionEvent>,
    pub events: VecDeque<SessionEvent>,
    pub evicted_event_revision: Option<u64>,
    pub paints: u64,
    pub human_help: Option<HumanHelp>,
}

impl Session {
    pub fn new(id: String) -> Self {
        let now = Instant::now();
        Self {
            id,
            worker: None,
            start: None,
            start_ms: 0.0,
            generation: 0,
            tabs: 0,
            url: String::new(),
            title: String::new(),
            state: SessionState::default(),
            uploads: UploadRegistry::default(),
            disk_bytes: 0,
            last_activity: now,
            created_at: now,
            revision: 0,
            baseline: None,
            revision_history: VecDeque::new(),
            ref_floor: 0,
            activity: NetworkActivity::default(),
            diagnostics: Diagnostics::default(),
            pending_events: Vec::new(),
            events: VecDeque::new(),
            evicted_event_revision: None,
            paints: 0,
            human_help: None,
        }
    }

    pub fn touch(&mut self) {
        self.last_activity = Instant::now();
    }

    pub fn origin_ms(&self) -> u64 {
        self.created_at.elapsed().as_millis() as u64
    }

    pub fn record_network(&mut self, call: NetworkCall<'_>) -> NetworkRequest {
        record_network_call(
            &mut self.diagnostics,
            &mut self.pending_events,
            self.created_at,
            call,
        )
    }

    pub fn record_download(
        &mut self,
        url: &str,
        filename: String,
        status: u16,
        bytes: u64,
        started: Instant,
    ) -> DownloadRecord {
        record_download_entry(
            &mut self.diagnostics,
            self.created_at,
            started,
            url,
            filename,
            status,
            bytes,
        )
    }

    pub fn record_console(&mut self, generation: u64, messages: &[ConsoleMessage]) {
        let at_ms = self.origin_ms();
        let mut events = self.diagnostics.record_console(generation, messages, at_ms);
        self.pending_events.append(&mut events);
    }

    pub fn commit_pending_events(&mut self, revision: u64) {
        let pending = std::mem::take(&mut self.pending_events);
        for mut event in pending {
            event.set_revision(revision);
            self.events.push_back(event);
            while self.events.len() > OBSERVE_EVENT_RETENTION {
                if let Some(evicted) = self.events.pop_front() {
                    let evicted_revision = evicted.revision();
                    self.evicted_event_revision = Some(
                        self.evicted_event_revision
                            .map_or(evicted_revision, |current| current.max(evicted_revision)),
                    );
                }
            }
        }
    }

    pub fn reset_after_crash(&mut self) {
        self.worker = None;
        self.generation = 0;
        self.tabs = 0;
        self.url.clear();
        self.title.clear();
        self.baseline = None;
        self.activity = NetworkActivity::default();
        self.pending_events.clear();
        self.human_help = None;
        self.diagnostics.reset_console_tracking();
    }
}
