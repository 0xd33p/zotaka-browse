use v8::ModuleStatus;

use zotaka_protocol::{PageError, PageErrorKind};

use super::RunStatus;
use super::errors::capture_error;
use super::exec::termination_signal;
use crate::host::{Host, HostGuard};
use imports::{dynamic_import_callback, import_meta_callback};
use loader::{ModuleFailure, compile_and_register, resolve_module_callback};

mod imports;
mod loader;

pub fn install_callbacks(isolate: &mut v8::OwnedIsolate) {
    isolate.set_promise_reject_callback(super::errors::promise_reject_callback);
    isolate.set_host_initialize_import_meta_object_callback(import_meta_callback);
    isolate.set_host_import_module_dynamically_callback(dynamic_import_callback);
}

impl super::IsolateState {
    pub fn run_module(
        &mut self,
        host: &Host,
        module_key: &str,
        meta_url: &str,
        source: &str,
    ) -> RunStatus {
        let guard = HostGuard::enter(host);
        let status = {
            v8::scope!(let scope, &mut self.isolate);
            let context = v8::Local::new(scope, &self.context);
            let scope = &mut v8::ContextScope::new(scope, context);
            let module = match compile_and_register(scope, host, module_key, meta_url, source) {
                Ok(module) => module,
                Err(ModuleFailure::Error(error)) => return RunStatus::Exception(error),
                Err(ModuleFailure::Terminated) => {
                    let signal = termination_signal(host, true).unwrap_or(1);
                    return RunStatus::Terminated(signal);
                }
            };
            if matches!(module.get_status(), ModuleStatus::Uninstantiated) {
                let instantiated = {
                    v8::tc_scope!(let tc, scope);
                    let result = module.instantiate_module(tc, resolve_module_callback);
                    if result == Some(true) {
                        Ok(())
                    } else if let Some(signal) = termination_signal(host, tc.has_terminated()) {
                        Err(RunStatus::Terminated(signal))
                    } else if tc.has_caught() {
                        Err(RunStatus::Exception(capture_error!(tc, module_key, true)))
                    } else {
                        Err(RunStatus::Exception(PageError::new(
                            PageErrorKind::SyntaxError,
                            "module instantiation failed",
                        )))
                    }
                };
                if let Err(status) = instantiated {
                    return status;
                }
            }
            let evaluated = {
                v8::tc_scope!(let tc, scope);
                match module.evaluate(tc) {
                    Some(_) => Ok(()),
                    None => {
                        if let Some(signal) = termination_signal(host, tc.has_terminated()) {
                            Err(RunStatus::Terminated(signal))
                        } else if tc.has_caught() {
                            Err(RunStatus::Exception(capture_error!(tc, module_key, true)))
                        } else {
                            Err(RunStatus::Exception(PageError::new(
                                PageErrorKind::Exception,
                                "module evaluation failed",
                            )))
                        }
                    }
                }
            };
            match evaluated {
                Ok(()) => RunStatus::Ok,
                Err(status) => status,
            }
        };
        drop(guard);
        status
    }
}
