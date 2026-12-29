use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::{MAX_TIMER_FIRINGS, PageRuntime, TIMER_BUDGET_MS};
use crate::host::SIGNAL_NONE;
use crate::watchdog::WatchdogToken;

enum TimerDue {
    Due(f64),
    Idle,
    Failed,
}

impl PageRuntime {
    pub(super) fn fire_due_timers_now(&mut self) {
        let mut firings = 0usize;
        while firings < MAX_TIMER_FIRINGS {
            let due = match self.next_timer_due_guarded() {
                TimerDue::Due(due) => due,
                TimerDue::Idle | TimerDue::Failed => return,
            };
            let now_ms = wall_clock_ms();
            if due > now_ms {
                return;
            }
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
            let run = state.fire_timer(&self.host, now_ms);
            if let Some(error) = run.error {
                self.host.record_error(error);
            }
            if let Some(terminated) = run.terminated {
                self.watchdog.disarm();
                self.handle_termination(terminated);
                return;
            }
            if !run.fired {
                self.watchdog.disarm();
                return;
            }
            firings += 1;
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
            self.flush_lifecycle();
            if self.isolate.is_none() {
                return;
            }
        }
    }

    pub(super) fn drain_timers(&mut self) {
        let deadline = Instant::now() + Duration::from_millis(TIMER_BUDGET_MS);
        let mut firings = 0usize;
        while firings < MAX_TIMER_FIRINGS {
            let due = match self.next_timer_due_guarded() {
                TimerDue::Due(due) => due,
                TimerDue::Idle | TimerDue::Failed => return,
            };
            let now_ms = wall_clock_ms();
            if due > now_ms {
                let wait_ms = due - now_ms;
                let remaining_ms = deadline
                    .saturating_duration_since(Instant::now())
                    .as_secs_f64()
                    * 1000.0;
                if wait_ms > remaining_ms || remaining_ms <= 0.0 {
                    return;
                }
                std::thread::sleep(Duration::from_secs_f64(wait_ms / 1000.0));
                continue;
            }
            let now_ms = wall_clock_ms();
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
            let run = state.fire_timer(&self.host, now_ms);
            if let Some(error) = run.error {
                self.host.record_error(error);
            }
            if let Some(terminated) = run.terminated {
                self.watchdog.disarm();
                self.handle_termination(terminated);
                return;
            }
            if !run.fired {
                self.watchdog.disarm();
                return;
            }
            firings += 1;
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
            self.flush_lifecycle();
            if self.isolate.is_none() {
                return;
            }
            if Instant::now() >= deadline {
                return;
            }
        }
    }

    fn next_timer_due_guarded(&mut self) -> TimerDue {
        let signal = Arc::clone(&self.host.signal);
        signal.store(SIGNAL_NONE, Ordering::SeqCst);
        let Some(state) = self.isolate.as_mut() else {
            return TimerDue::Idle;
        };
        let token = WatchdogToken::new(state.handle());
        self.watchdog.arm(
            token,
            u64::from(self.settings.timeout_ms),
            Arc::clone(&signal),
        );
        let due = state.next_timer_due(&self.host);
        self.watchdog.disarm();
        let signal_value = signal.load(Ordering::SeqCst);
        if signal_value != SIGNAL_NONE {
            self.handle_termination(signal_value);
            return TimerDue::Failed;
        }
        match due {
            Ok(Some(due)) => TimerDue::Due(due),
            Ok(None) => TimerDue::Idle,
            Err(error) => {
                self.host.record_error(error);
                TimerDue::Failed
            }
        }
    }
}

fn wall_clock_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}
