use std::sync::Arc;
use std::sync::atomic::Ordering;

use zotaka_protocol::{PageError, PageErrorKind};

use super::PageRuntime;
use crate::host::SIGNAL_NONE;
use crate::isolate::RunStatus;
use crate::watchdog::WatchdogToken;

impl PageRuntime {
    pub(super) fn run_module_source(&mut self, module_key: &str, meta_url: &str, source: &str) {
        if self.isolate.is_none()
            && let Err(error) = self.ensure_isolate()
        {
            self.host.record_error(PageError::new(
                PageErrorKind::Exception,
                format!("failed to create isolate: {error}"),
            ));
            return;
        }
        let signal = Arc::clone(&self.host.signal);
        signal.store(SIGNAL_NONE, Ordering::SeqCst);
        let timeout_ms = u64::from(self.settings.timeout_ms);
        let Some(state) = self.isolate.as_mut() else {
            return;
        };
        let token = WatchdogToken::new(state.handle());
        self.watchdog.arm(token, timeout_ms, Arc::clone(&signal));
        let status = state.run_module(&self.host, module_key, meta_url, source);
        match status {
            RunStatus::Ok => {
                let checkpoint = state.checkpoint(&self.host);
                self.watchdog.disarm();
                if let Some(terminated) = checkpoint {
                    self.handle_termination(terminated);
                }
            }
            RunStatus::Exception(error) => {
                self.host.record_error(error);
                let checkpoint = state.checkpoint(&self.host);
                self.watchdog.disarm();
                if let Some(terminated) = checkpoint {
                    self.handle_termination(terminated);
                }
            }
            RunStatus::Terminated(terminated) => {
                self.watchdog.disarm();
                self.handle_termination(terminated);
            }
        }
    }
}
