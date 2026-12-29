use std::sync::Arc;
use std::sync::atomic::AtomicU8;

pub struct WatchdogToken {
    handle: v8::IsolateHandle,
}

impl WatchdogToken {
    pub fn new(handle: v8::IsolateHandle) -> Self {
        Self { handle }
    }

    pub fn terminate(&self) -> bool {
        self.handle.terminate_execution()
    }
}

pub trait Watchdog: Send + Sync {
    fn arm(&self, token: WatchdogToken, timeout_ms: u64, signal: Arc<AtomicU8>);
    fn disarm(&self);
}

pub struct NoWatchdog;

impl Watchdog for NoWatchdog {
    fn arm(&self, _token: WatchdogToken, _timeout_ms: u64, _signal: Arc<AtomicU8>) {}
    fn disarm(&self) {}
}
