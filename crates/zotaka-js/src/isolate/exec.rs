use std::sync::atomic::Ordering;

use zotaka_protocol::{PageError, PageErrorKind};

use super::errors::capture_error;
use super::{ActionRun, IsolateState, LifecycleRun, RunStatus, TimerRun, termination_error};
use crate::host::{Host, HostGuard, SIGNAL_NONE, SIGNAL_TIMEOUT};

pub enum TruthyRun {
    Truthy,
    Falsy,
    CompileError(String),
    Error(PageError),
    Terminated(u8),
}

pub enum FetchResolveRun {
    Ok,
    Error(PageError),
    Terminated(u8),
}

impl IsolateState {
    pub fn run_script(&mut self, host: &Host, source: &str, origin_name: &str) -> RunStatus {
        let guard = HostGuard::enter(host);
        let status = {
            v8::scope!(let scope, &mut self.isolate);
            let context = v8::Local::new(scope, &self.context);
            let scope = &mut v8::ContextScope::new(scope, context);
            v8::tc_scope!(let tc, scope);
            let source_string = v8::String::new(tc, source).expect("script source");
            let origin_value: v8::Local<v8::Value> =
                v8::String::new(tc, origin_name).expect("origin").into();
            let origin = v8::ScriptOrigin::new(
                tc,
                origin_value,
                0,
                0,
                false,
                -1,
                None,
                false,
                false,
                false,
                None,
            );
            let compiled = v8::Script::compile(tc, source_string, Some(&origin));
            let compiled_ok = compiled.is_some();
            if let Some(script) = compiled {
                let _ = script.run(tc);
            }
            if let Some(signal) = termination_signal(host, tc.has_terminated()) {
                RunStatus::Terminated(signal)
            } else if tc.has_caught() {
                RunStatus::Exception(capture_error!(tc, origin_name, compiled_ok))
            } else {
                RunStatus::Ok
            }
        };
        drop(guard);
        status
    }

    pub fn checkpoint(&mut self, host: &Host) -> Option<u8> {
        let guard = HostGuard::enter(host);
        self.isolate.perform_microtask_checkpoint();
        host.commit_pending_rejections();
        let terminating = self.isolate.is_execution_terminating();
        drop(guard);
        let signal = host.signal.load(Ordering::SeqCst);
        let terminated = terminating || signal != SIGNAL_NONE;
        terminated.then(|| effective_signal(signal))
    }

    pub fn evaluate_truthy(&mut self, host: &Host, expression: &str) -> TruthyRun {
        let guard = HostGuard::enter(host);
        let outcome = {
            v8::scope!(let scope, &mut self.isolate);
            let context = v8::Local::new(scope, &self.context);
            let scope = &mut v8::ContextScope::new(scope, context);
            v8::tc_scope!(let tc, scope);
            let source = v8::String::new(tc, expression).expect("state expression");
            let origin_value: v8::Local<v8::Value> =
                v8::String::new(tc, "<state>").expect("origin").into();
            let origin = v8::ScriptOrigin::new(
                tc,
                origin_value,
                0,
                0,
                false,
                -1,
                None,
                false,
                false,
                false,
                None,
            );
            match v8::Script::compile(tc, source, Some(&origin)) {
                None => {
                    if let Some(signal) = termination_signal(host, tc.has_terminated()) {
                        TruthyRun::Terminated(signal)
                    } else {
                        let message = tc
                            .message()
                            .map(|message| message.get(tc).to_rust_string_lossy(tc))
                            .filter(|text: &String| !text.is_empty())
                            .or_else(|| {
                                tc.exception()
                                    .map(|exception| exception.to_rust_string_lossy(tc))
                            })
                            .unwrap_or_else(|| "state expression failed to compile".to_owned());
                        TruthyRun::CompileError(message)
                    }
                }
                Some(script) => {
                    let value = script.run(tc);
                    if let Some(signal) = termination_signal(host, tc.has_terminated()) {
                        TruthyRun::Terminated(signal)
                    } else if tc.has_caught() {
                        TruthyRun::Error(capture_error!(tc, "<state>", true))
                    } else {
                        match value {
                            Some(value) if value.boolean_value(tc) => TruthyRun::Truthy,
                            _ => TruthyRun::Falsy,
                        }
                    }
                }
            }
        };
        drop(guard);
        outcome
    }

    pub fn resolve_fetch(
        &mut self,
        host: &Host,
        request_id: u64,
        payload_json: &str,
    ) -> FetchResolveRun {
        let guard = HostGuard::enter(host);
        let outcome = {
            v8::scope!(let scope, &mut self.isolate);
            let context = v8::Local::new(scope, &self.context);
            let scope = &mut v8::ContextScope::new(scope, context);
            v8::tc_scope!(let tc, scope);
            let global = context.global(tc);
            let key = v8::String::new(tc, "__zotakaResolveFetch").expect("fetch resolver key");
            let function = global
                .get(tc, key.into())
                .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok());
            if let Some(function) = function {
                let id_value: v8::Local<v8::Value> = v8::Number::new(tc, request_id as f64).into();
                let payload_value: v8::Local<v8::Value> = v8::String::new(tc, payload_json)
                    .expect("fetch payload")
                    .into();
                let _ = function.call(tc, global.into(), &[id_value, payload_value]);
            }
            if let Some(signal) = termination_signal(host, tc.has_terminated()) {
                FetchResolveRun::Terminated(signal)
            } else if tc.has_caught() {
                FetchResolveRun::Error(capture_error!(tc, "__zotakaResolveFetch", true))
            } else {
                FetchResolveRun::Ok
            }
        };
        drop(guard);
        outcome
    }

    pub fn next_timer_due(&mut self, host: &Host) -> Result<Option<f64>, PageError> {
        let guard = HostGuard::enter(host);
        let result = call_global(
            &mut self.isolate,
            &self.context,
            "__zotakaNextTimerDue",
            &[],
            host,
        );
        drop(guard);
        match result {
            GlobalCall::Value(value) => {
                let due = value.unwrap_or(-1.0);
                Ok((due >= 0.0).then_some(due))
            }
            GlobalCall::Error(error) => Err(error),
            GlobalCall::Terminated(signal) => Err(termination_error(signal, 0)),
        }
    }

    pub fn flush_lifecycle(&mut self, host: &Host, now: f64) -> LifecycleRun {
        let guard = HostGuard::enter(host);
        let result = call_global(
            &mut self.isolate,
            &self.context,
            "__zotakaFlushLifecycle",
            &[now],
            host,
        );
        drop(guard);
        match result {
            GlobalCall::Value(value) => LifecycleRun {
                progress: value.unwrap_or(0.0) > 0.5,
                error: None,
                terminated: None,
            },
            GlobalCall::Error(error) => LifecycleRun {
                progress: false,
                error: Some(error),
                terminated: None,
            },
            GlobalCall::Terminated(signal) => LifecycleRun {
                progress: false,
                error: None,
                terminated: Some(signal),
            },
        }
    }

    pub fn run_action(&mut self, host: &Host, op: &str, handle: i32, args_json: &str) -> ActionRun {
        let guard = HostGuard::enter(host);
        let result = {
            v8::scope!(let scope, &mut self.isolate);
            let context = v8::Local::new(scope, &self.context);
            let scope = &mut v8::ContextScope::new(scope, context);
            v8::tc_scope!(let tc, scope);
            let global = context.global(tc);
            let key = v8::String::new(tc, "__zotakaRunAction").expect("action key");
            let function = global
                .get(tc, key.into())
                .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok());
            let mut result_value = None;
            if let Some(function) = function {
                let op_value = v8::String::new(tc, op).expect("action op");
                let handle_value = v8::Integer::new(tc, handle);
                let args_value = v8::String::new(tc, args_json).expect("action args");
                result_value = function.call(
                    tc,
                    global.into(),
                    &[op_value.into(), handle_value.into(), args_value.into()],
                );
            }
            if let Some(signal) = termination_signal(host, tc.has_terminated()) {
                ActionRun::Terminated(signal)
            } else if tc.has_caught() {
                ActionRun::Error(capture_error!(tc, "__zotakaRunAction", true))
            } else {
                ActionRun::Json(
                    result_value
                        .map(|value| value.to_rust_string_lossy(tc))
                        .unwrap_or_default(),
                )
            }
        };
        drop(guard);
        result
    }

    pub fn fire_timer(&mut self, host: &Host, now: f64) -> TimerRun {
        let guard = HostGuard::enter(host);
        let result = {
            v8::scope!(let scope, &mut self.isolate);
            let context = v8::Local::new(scope, &self.context);
            let scope = &mut v8::ContextScope::new(scope, context);
            v8::tc_scope!(let tc, scope);
            let global = context.global(tc);
            let key = v8::String::new(tc, "__zotakaFireTimer").expect("fire key");
            let function = global
                .get(tc, key.into())
                .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok());
            let fired_value = function.and_then(|function| {
                let now_value: v8::Local<v8::Value> = v8::Number::new(tc, now).into();
                function.call(tc, global.into(), &[now_value])
            });
            if let Some(signal) = termination_signal(host, tc.has_terminated()) {
                TimerRun {
                    fired: true,
                    error: None,
                    terminated: Some(signal),
                }
            } else if tc.has_caught() {
                TimerRun {
                    fired: true,
                    error: Some(capture_error!(tc, "__zotakaFireTimer", true)),
                    terminated: None,
                }
            } else {
                let fired = fired_value.is_some_and(|value| value.boolean_value(tc));
                TimerRun {
                    fired,
                    error: None,
                    terminated: None,
                }
            }
        };
        drop(guard);
        result
    }
}

enum GlobalCall {
    Value(Option<f64>),
    Error(PageError),
    Terminated(u8),
}

pub(super) fn effective_signal(signal: u8) -> u8 {
    if signal == SIGNAL_NONE {
        SIGNAL_TIMEOUT
    } else {
        signal
    }
}

pub(super) fn termination_signal(host: &Host, terminated: bool) -> Option<u8> {
    let signal = host.signal.load(Ordering::SeqCst);
    (terminated || signal != SIGNAL_NONE).then(|| effective_signal(signal))
}

fn call_global(
    isolate: &mut v8::OwnedIsolate,
    context: &v8::Global<v8::Context>,
    name: &str,
    args: &[f64],
    host: &Host,
) -> GlobalCall {
    v8::scope!(let scope, isolate);
    let context = v8::Local::new(scope, context);
    let scope = &mut v8::ContextScope::new(scope, context);
    v8::tc_scope!(let tc, scope);
    let global = context.global(tc);
    let key = v8::String::new(tc, name).expect("global key");
    let Some(function) = global
        .get(tc, key.into())
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    else {
        return GlobalCall::Error(PageError::new(
            PageErrorKind::Exception,
            format!("missing runtime function: {name}"),
        ));
    };
    let values: Vec<v8::Local<v8::Value>> = args
        .iter()
        .map(|value| v8::Number::new(tc, *value).into())
        .collect();
    let result = function.call(tc, global.into(), &values);
    if let Some(signal) = termination_signal(host, tc.has_terminated()) {
        return GlobalCall::Terminated(signal);
    }
    if tc.has_caught() {
        return GlobalCall::Error(capture_error!(tc, name, true));
    }
    GlobalCall::Value(result.and_then(|value| value.number_value(tc)))
}
