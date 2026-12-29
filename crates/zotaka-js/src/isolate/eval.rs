use zotaka_protocol::PageError;

use super::IsolateState;
use super::errors::capture_error;
use super::exec::termination_signal;
use crate::host::{Host, HostGuard};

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
}
