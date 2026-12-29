use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;

#[derive(Default)]
pub struct Metrics {
    pub sessions_created: AtomicU64,
    pub sessions_reaped: AtomicU64,
    pub warm_starts: AtomicU64,
    pub cold_starts: AtomicU64,
    pub worker_spawns: AtomicU64,
    pub worker_crashes: AtomicU64,
    pub paints: AtomicU64,
    warm_start_ms: Mutex<Option<f64>>,
    cold_start_ms: Mutex<Option<f64>>,
    last_spawn_error: Mutex<Option<String>>,
}

#[derive(Serialize, Clone)]
pub struct MetricsSnapshot {
    pub sessions_created: u64,
    pub sessions_reaped: u64,
    pub warm_starts: u64,
    pub cold_starts: u64,
    pub worker_spawns: u64,
    pub worker_crashes: u64,
    pub paints: u64,
    pub warm_start_ms: Option<f64>,
    pub cold_start_ms: Option<f64>,
    pub last_spawn_error: Option<String>,
}

impl Metrics {
    pub fn record_warm_start(&self, elapsed_ms: f64) {
        self.warm_starts.fetch_add(1, Ordering::SeqCst);
        *lock(&self.warm_start_ms) = Some(round_ms(elapsed_ms));
    }

    pub fn record_cold_start(&self, elapsed_ms: f64) {
        self.cold_starts.fetch_add(1, Ordering::SeqCst);
        *lock(&self.cold_start_ms) = Some(round_ms(elapsed_ms));
    }

    pub fn record_spawn(&self) {
        self.worker_spawns.fetch_add(1, Ordering::SeqCst);
    }

    pub fn record_crash(&self) {
        self.worker_crashes.fetch_add(1, Ordering::SeqCst);
    }

    pub fn record_spawn_error(&self, message: String) {
        *lock(&self.last_spawn_error) = Some(message);
    }

    pub fn record_paint(&self) {
        self.paints.fetch_add(1, Ordering::SeqCst);
    }

    pub fn snapshot(&self) -> MetricsSnapshot {
        MetricsSnapshot {
            sessions_created: self.sessions_created.load(Ordering::SeqCst),
            sessions_reaped: self.sessions_reaped.load(Ordering::SeqCst),
            warm_starts: self.warm_starts.load(Ordering::SeqCst),
            cold_starts: self.cold_starts.load(Ordering::SeqCst),
            worker_spawns: self.worker_spawns.load(Ordering::SeqCst),
            worker_crashes: self.worker_crashes.load(Ordering::SeqCst),
            paints: self.paints.load(Ordering::SeqCst),
            warm_start_ms: *lock(&self.warm_start_ms),
            cold_start_ms: *lock(&self.cold_start_ms),
            last_spawn_error: lock(&self.last_spawn_error).clone(),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn round_ms(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}
