use std::time::{Duration, Instant};

use crate::daemon::delta::TreeLines;
use crate::state::SessionState;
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
    pub disk_bytes: u64,
    pub last_activity: Instant,
    pub revision: u64,
    pub baseline: Option<PageBaseline>,
    pub ref_floor: u64,
    pub activity: NetworkActivity,
}

impl Session {
    pub fn new(id: String) -> Self {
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
            disk_bytes: 0,
            last_activity: Instant::now(),
            revision: 0,
            baseline: None,
            ref_floor: 0,
            activity: NetworkActivity::default(),
        }
    }

    pub fn touch(&mut self) {
        self.last_activity = Instant::now();
    }

    pub fn reset_after_crash(&mut self) {
        self.worker = None;
        self.generation = 0;
        self.tabs = 0;
        self.url.clear();
        self.title.clear();
        self.baseline = None;
        self.activity = NetworkActivity::default();
    }
}
