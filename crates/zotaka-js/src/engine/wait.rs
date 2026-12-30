use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde_json::json;
use zotaka_protocol::{
    FetchDelivery, ProtocolError, SessionOp, SessionReply, WaitCheck, decode_text, header_value,
};

use super::{PageRuntime, WaitStepOutcome, internal_error};
use crate::host::{FetchBridge, FetchOutcome, SIGNAL_NONE, SessionBridge};
use crate::isolate::{FetchResolveRun, TruthyRun};
use crate::watchdog::WatchdogToken;

impl PageRuntime {
    pub fn wait_step<F, S>(
        &mut self,
        check: &WaitCheck,
        deliveries: &[FetchDelivery],
        fetch: &mut F,
        session: &mut S,
    ) -> Result<WaitStepOutcome, ProtocolError>
    where
        F: FnMut(&str, &[(String, String)], &str, bool) -> FetchOutcome,
        S: FnMut(SessionOp) -> SessionReply,
    {
        self.host.set_fetch(Some(FetchBridge::new(fetch)));
        self.host.set_session(Some(SessionBridge::new(session)));
        self.host.set_defer_fetch(true);
        let result = self.run_wait_step(check, deliveries);
        self.host.set_defer_fetch(false);
        self.host.set_session(None);
        self.host.set_fetch(None);
        result
    }

    fn run_wait_step(
        &mut self,
        check: &WaitCheck,
        deliveries: &[FetchDelivery],
    ) -> Result<WaitStepOutcome, ProtocolError> {
        self.ensure_isolate().map_err(internal_error)?;
        self.deliver_fetches(deliveries);
        if self.isolate.is_some() {
            self.fire_due_timers_now();
            self.flush_lifecycle();
        }
        let (met, check_error) = self.evaluate_check(check);
        let (url, title, generation) = {
            let page = self.host.page.borrow();
            (page.url().to_owned(), page.title(), page.generation())
        };
        Ok(WaitStepOutcome {
            met,
            check_error,
            url,
            title,
            generation,
            page_errors: self.host.page_errors(),
            console: self.host.console_messages(),
        })
    }

    fn deliver_fetches(&mut self, deliveries: &[FetchDelivery]) {
        for delivery in deliveries {
            if self.isolate.is_none() && self.ensure_isolate().is_err() {
                return;
            }
            let signal = Arc::clone(&self.host.signal);
            signal.store(SIGNAL_NONE, Ordering::SeqCst);
            let timeout_ms = u64::from(self.settings.timeout_ms);
            let payload = delivery_payload(delivery);
            let Some(state) = self.isolate.as_mut() else {
                return;
            };
            let token = WatchdogToken::new(state.handle());
            self.watchdog.arm(token, timeout_ms, Arc::clone(&signal));
            let run = state.resolve_fetch(&self.host, delivery.request_id, &payload);
            let checkpoint = match run {
                FetchResolveRun::Terminated(_) => None,
                _ => state.checkpoint(&self.host),
            };
            self.watchdog.disarm();
            match run {
                FetchResolveRun::Error(error) => {
                    self.host.record_error(error);
                }
                FetchResolveRun::Terminated(signal) => {
                    self.handle_termination(signal);
                    return;
                }
                FetchResolveRun::Ok => {}
            }
            if let Some(terminated) = checkpoint {
                self.handle_termination(terminated);
                return;
            }
        }
    }

    fn evaluate_check(&mut self, check: &WaitCheck) -> (bool, Option<String>) {
        match check {
            WaitCheck::NetworkQuiet => (false, None),
            WaitCheck::Selector(selector) => {
                match self.host.page.borrow_mut().select_visible(selector) {
                    Ok(found) => (found, None),
                    Err(error) => (
                        false,
                        Some(format!("invalid selector {selector:?}: {error}")),
                    ),
                }
            }
            WaitCheck::Text(text) => (
                self.host.page.borrow_mut().visible_text_contains(text),
                None,
            ),
            WaitCheck::TextGone(text) => (
                !self.host.page.borrow_mut().visible_text_contains(text),
                None,
            ),
            WaitCheck::State(expression) => self.evaluate_state(expression),
        }
    }

    fn evaluate_state(&mut self, expression: &str) -> (bool, Option<String>) {
        if self.isolate.is_none()
            && let Err(error) = self.ensure_isolate()
        {
            return (false, Some(format!("isolate unavailable: {error}")));
        }
        let signal = Arc::clone(&self.host.signal);
        signal.store(SIGNAL_NONE, Ordering::SeqCst);
        let timeout_ms = u64::from(self.settings.timeout_ms);
        let Some(state) = self.isolate.as_mut() else {
            return (false, None);
        };
        let token = WatchdogToken::new(state.handle());
        self.watchdog.arm(token, timeout_ms, Arc::clone(&signal));
        let run = state.evaluate_truthy(&self.host, expression);
        let checkpoint = match run {
            TruthyRun::Terminated(_) => None,
            _ => state.checkpoint(&self.host),
        };
        self.watchdog.disarm();
        if let Some(terminated) = checkpoint {
            self.handle_termination(terminated);
            return (false, None);
        }
        match run {
            TruthyRun::Truthy => (true, None),
            TruthyRun::Falsy => (false, None),
            TruthyRun::CompileError(message) => {
                (false, Some(format!("invalid state expression: {message}")))
            }
            TruthyRun::Error(error) => {
                self.host.record_error(error);
                (false, None)
            }
            TruthyRun::Terminated(signal) => {
                self.handle_termination(signal);
                (false, None)
            }
        }
    }
}

fn delivery_payload(delivery: &FetchDelivery) -> String {
    match &delivery.error {
        Some(error) => json!({ "failed": true, "error": error }).to_string(),
        None => json!({
            "failed": false,
            "url": delivery.url,
            "status": delivery.status,
            "statusText": delivery.status_text,
            "headers": delivery.headers,
            "body": decode_text(&delivery.body, header_value(&delivery.headers, "content-type")),
        })
        .to_string(),
    }
}
