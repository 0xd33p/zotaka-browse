use std::time::Instant;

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
    }
}
