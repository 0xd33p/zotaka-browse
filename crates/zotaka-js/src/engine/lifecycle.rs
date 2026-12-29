use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::{MAX_LIFECYCLE_PASSES, PageRuntime};
use crate::host::SIGNAL_NONE;
use crate::watchdog::WatchdogToken;

impl PageRuntime {
    pub(super) fn flush_lifecycle(&mut self) {
        for _ in 0..MAX_LIFECYCLE_PASSES {
            if self.isolate.is_none() {
                return;
            }
            let now = self.host.now_ms();
            let signal = Arc::clone(&self.host.signal);
            signal.store(SIGNAL_NONE, Ordering::SeqCst);
            let Some(state) = self.isolate.as_mut() else {
                return;
            };
            let token = WatchdogToken::new(state.handle());
            self.watchdog.arm(
                token,
                u64::from(self.settings.timeout_ms),
                Arc::clone(&signal),
            );
            let run = state.flush_lifecycle(&self.host, now);
            if let Some(terminated) = run.terminated {
                self.watchdog.disarm();
                self.handle_termination(terminated);
                return;
            }
            if let Some(error) = run.error {
                self.watchdog.disarm();
                self.host.record_error(error);
                return;
            }
            let Some(state) = self.isolate.as_mut() else {
                self.watchdog.disarm();
                return;
            };
            let checkpoint = state.checkpoint(&self.host);
            self.watchdog.disarm();
            if let Some(terminated) = checkpoint {
                self.handle_termination(terminated);
                return;
            }
            if !run.progress {
                return;
            }
        }
    }
}
