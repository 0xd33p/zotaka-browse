use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::host::SIGNAL_NONE;
use url::Url;
use zotaka_protocol::{PageError, PageErrorKind, ProtocolError};

use super::{
    FetchedResource, MAX_EXTERNAL_SCRIPTS, MAX_SCRIPT_BYTES, NavigateOutcome, PageRuntime,
    ScriptSettings, internal_error,
};
use crate::isolate::RunStatus;
use crate::watchdog::WatchdogToken;

impl PageRuntime {
    pub fn load_and_run(
        &mut self,
        url: &str,
        body: &[u8],
        settings: ScriptSettings,
        fetch: &mut dyn FnMut(&str) -> Result<FetchedResource, String>,
    ) -> Result<NavigateOutcome, ProtocolError> {
        self.settings = settings;
        {
            let mut page = self.host.page.borrow_mut();
            page.load(url, body)?;
        }
        self.host.clear_activity();
        *self.host.url.borrow_mut() = url.to_owned();
        self.ensure_isolate().map_err(internal_error)?;
        let scripts = self.host.page.borrow().dom().scripts();
        let mut external_count = 0usize;
        for (index, script) in scripts.iter().enumerate() {
            if script.module {
                let source = script
                    .src
                    .as_ref()
                    .map(|src| resolve_url(url, src).unwrap_or_else(|_| src.clone()))
                    .unwrap_or_else(|| inline_source_name(url, index));
                self.host.record_error(
                    PageError::new(
                        PageErrorKind::Unsupported,
                        "ES modules are not supported yet",
                    )
                    .at(Some(source), None, None),
                );
                continue;
            }
            let (code, source_name) = match &script.src {
                Some(src) => {
                    external_count += 1;
                    if external_count > MAX_EXTERNAL_SCRIPTS {
                        self.host.record_error(
                            PageError::new(
                                PageErrorKind::Network,
                                format!("external script limit exceeded: {MAX_EXTERNAL_SCRIPTS}"),
                            )
                            .at(Some(src.clone()), None, None),
                        );
                        continue;
                    }
                    let resolved = match resolve_url(url, src) {
                        Ok(resolved) => resolved,
                        Err(error) => {
                            self.host.record_error(
                                PageError::new(PageErrorKind::Network, error).at(
                                    Some(src.clone()),
                                    None,
                                    None,
                                ),
                            );
                            continue;
                        }
                    };
                    let fetched = match fetch(&resolved) {
                        Ok(fetched) => fetched,
                        Err(error) => {
                            self.host.record_error(
                                PageError::new(PageErrorKind::Network, error).at(
                                    Some(resolved),
                                    None,
                                    None,
                                ),
                            );
                            continue;
                        }
                    };
                    if fetched.body.len() > MAX_SCRIPT_BYTES {
                        self.host.record_error(
                            PageError::new(
                                PageErrorKind::Network,
                                format!("external script exceeds {MAX_SCRIPT_BYTES} bytes"),
                            )
                            .at(Some(resolved), None, None),
                        );
                        continue;
                    }
                    let name = if fetched.url.is_empty() {
                        resolved
                    } else {
                        fetched.url
                    };
                    (String::from_utf8_lossy(&fetched.body).into_owned(), name)
                }
                None => (script.inline.clone(), inline_source_name(url, index)),
            };
            self.run_source(&code, &source_name);
        }
        self.drain_timers();
        let page = self.host.page.borrow();
        Ok(NavigateOutcome {
            url: page.url().to_owned(),
            title: page.title(),
            generation: page.generation(),
            page_errors: self.host.page_errors(),
            console: self.host.console_messages(),
        })
    }

    fn run_source(&mut self, source: &str, origin_name: &str) {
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

fn resolve_url(base: &str, reference: &str) -> Result<String, String> {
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

fn inline_source_name(url: &str, index: usize) -> String {
    format!("{url}#script-{index}")
}
