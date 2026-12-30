use std::sync::Arc;
use std::sync::atomic::Ordering;

use url::Url;
use zotaka_protocol::{PageError, PageErrorKind, decode_text, header_value};

use super::{PageRuntime, validate_script_resource};
use crate::host::SIGNAL_NONE;
use crate::isolate::RunStatus;
use crate::watchdog::WatchdogToken;

impl PageRuntime {
    pub(super) fn load_module_script(
        &mut self,
        url: &str,
        index: usize,
        script: &zotaka_core::dom::ScriptElement,
    ) {
        let (source, module_key, meta_url) = match &script.src {
            Some(src) => {
                let resolved = match resolve_url(url, src) {
                    Ok(resolved) => resolved,
                    Err(error) => {
                        self.host.record_network_error(error, src.clone());
                        return;
                    }
                };
                if self.host.loader.borrow().modules.contains_key(&resolved) {
                    return;
                }
                if let Some(error) = self.host.cached_module_failure(&resolved) {
                    self.host.record_error(error);
                    return;
                }
                if let Err(error) = self.host.reserve_module_attempt(&resolved) {
                    self.host.record_error(error);
                    return;
                }
                let fetched = match self.host.fetch_resource(&resolved, &[], "module") {
                    Ok(fetched) => fetched,
                    Err(message) => {
                        let error = PageError::new(
                            PageErrorKind::Network,
                            format!("failed to fetch module {resolved}: {message}"),
                        )
                        .at(Some(resolved.clone()), None, None);
                        self.host.cache_module_failure(&resolved, &error);
                        self.host.record_error(error);
                        return;
                    }
                };
                if let Err(error) = validate_script_resource(&fetched, "module", &resolved) {
                    self.host.cache_module_failure(&resolved, &error);
                    self.host.record_error(error);
                    return;
                }
                let final_url = if fetched.url.is_empty() {
                    resolved
                } else {
                    fetched.url
                };
                (
                    decode_text(
                        &fetched.body,
                        header_value(&fetched.headers, "content-type"),
                    ),
                    final_url.clone(),
                    final_url,
                )
            }
            None => {
                let key = inline_source_name(url, index);
                if let Err(error) = self.host.reserve_module_attempt(&key) {
                    self.host.record_error(error);
                    return;
                }
                (script.inline.clone(), key, url.to_owned())
            }
        };
        self.run_module_source(&module_key, &meta_url, &source);
    }
    pub(super) fn run_source(&mut self, source: &str, origin_name: &str) {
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
        let status = state.run_script(&self.host, source, origin_name);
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

pub(super) fn resolve_url(base: &str, reference: &str) -> Result<String, String> {
    let base_url = Url::parse(base).map_err(|error| format!("invalid page URL: {error}"))?;
    let joined = base_url
        .join(reference)
        .map_err(|error| format!("invalid script URL {reference:?}: {error}"))?;
    if !matches!(joined.scheme(), "http" | "https") {
        return Err(format!(
            "unsupported script URL scheme: {}",
            joined.scheme()
        ));
    }
    Ok(joined.to_string())
}

pub(super) fn inline_source_name(url: &str, index: usize) -> String {
    format!("{url}#script-{index}")
}
