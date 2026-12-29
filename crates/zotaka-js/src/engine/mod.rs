use std::sync::Arc;
use std::time::Instant;

use zotaka_core::Page;
use zotaka_protocol::{
    ConsoleMessage, ErrorCode, PageError, PageErrorKind, ProtocolError, ScreenshotAnnotation,
    SessionOp, SessionReply, SnapshotOptions,
};

use crate::host::{FetchBridge, FetchOutcome, FetchedResource, Host, SessionBridge};
use crate::isolate::{IsolateState, termination_error};
use crate::watchdog::Watchdog;

mod actions;
mod lifecycle;
mod modules;
mod read;
mod script_loader;
mod scripts;
mod timers;
mod wait;

pub const MAX_EXTERNAL_SCRIPTS: usize = 16;
pub const MAX_SCRIPT_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_TIMER_FIRINGS: usize = 256;
pub const TIMER_BUDGET_MS: u64 = 500;
pub const MAX_LIFECYCLE_PASSES: usize = 8;
pub const DEFAULT_TIMEOUT_MS: u32 = 1000;
pub const DEFAULT_HEAP_MAX_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptSettings {
    pub timeout_ms: u32,
    pub heap_max_bytes: u64,
}

impl Default for ScriptSettings {
    fn default() -> Self {
        Self {
            timeout_ms: DEFAULT_TIMEOUT_MS,
            heap_max_bytes: DEFAULT_HEAP_MAX_BYTES,
        }
    }
}

pub struct NavigateOutcome {
    pub url: String,
    pub title: String,
    pub generation: u64,
    pub page_errors: Vec<PageError>,
    pub console: Vec<ConsoleMessage>,
    pub reload: bool,
}

pub struct SnapshotOutcome {
    pub url: String,
    pub title: String,
    pub generation: u64,
    pub text: String,
    pub tree: String,
    pub refs_next: u64,
    pub page_errors: Vec<PageError>,
    pub console: Vec<ConsoleMessage>,
}

pub struct ActOutcome {
    pub navigation: Option<String>,
    pub reload: bool,
    pub page_errors: Vec<PageError>,
}

pub struct WaitStepOutcome {
    pub met: bool,
    pub check_error: Option<String>,
    pub url: String,
    pub title: String,
    pub generation: u64,
    pub page_errors: Vec<PageError>,
    pub console: Vec<ConsoleMessage>,
}

pub struct ReadOutcome {
    pub url: String,
    pub title: String,
    pub generation: u64,
    pub content: String,
}

pub struct ScreenshotOutcome {
    pub url: String,
    pub title: String,
    pub generation: u64,
    pub width: u32,
    pub height: u32,
    pub png: Vec<u8>,
    pub annotations: Vec<ScreenshotAnnotation>,
    pub refs_next: u64,
}

pub struct PageRuntime {
    host: Box<Host>,
    isolate: Option<IsolateState>,
    heap_limit: u64,
    watchdog: Arc<dyn Watchdog>,
    settings: ScriptSettings,
    page_create_us: Option<u32>,
}

impl PageRuntime {
    pub fn new(page: Page, watchdog: Arc<dyn Watchdog>) -> Self {
        Self {
            host: Box::new(Host::new(page)),
            isolate: None,
            heap_limit: 0,
            watchdog,
            settings: ScriptSettings::default(),
            page_create_us: None,
        }
    }

    pub fn prepare(&mut self) -> Result<u32, String> {
        self.ensure_isolate()
    }

    pub fn page_create_us(&self) -> Option<u32> {
        self.page_create_us
    }

    pub fn snapshot_loaded(&self) -> bool {
        self.host.snapshot_loaded.get()
    }

    pub fn snapshot(
        &mut self,
        options: &SnapshotOptions,
    ) -> Result<SnapshotOutcome, ProtocolError> {
        let mut no_fetch = |_: &str, _: &[(String, String)]| -> Result<FetchedResource, String> {
            Err("network access is unavailable".to_owned())
        };
        self.snapshot_with_fetch(options, &mut no_fetch)
    }

    pub fn snapshot_with_fetch<F>(
        &mut self,
        options: &SnapshotOptions,
        fetch: &mut F,
    ) -> Result<SnapshotOutcome, ProtocolError>
    where
        F: FnMut(&str, &[(String, String)]) -> Result<FetchedResource, String>,
    {
        let mut adapted =
            |url: &str, headers: &[(String, String)], _kind: &str, _defer: bool| match fetch(
                url, headers,
            ) {
                Ok(resource) => FetchOutcome::Ready(resource),
                Err(message) => FetchOutcome::Failed(message),
            };
        let mut no_session =
            |_: SessionOp| SessionReply::Error("session state is unavailable".to_owned());
        self.snapshot_with_session(options, &mut adapted, &mut no_session)
    }

    pub fn snapshot_with_session<F, S>(
        &mut self,
        options: &SnapshotOptions,
        fetch: &mut F,
        session: &mut S,
    ) -> Result<SnapshotOutcome, ProtocolError>
    where
        F: FnMut(&str, &[(String, String)], &str, bool) -> FetchOutcome,
        S: FnMut(SessionOp) -> SessionReply,
    {
        self.host.set_fetch(Some(FetchBridge::new(fetch)));
        self.host.set_session(Some(SessionBridge::new(session)));
        self.flush_lifecycle();
        self.host.set_session(None);
        self.host.set_fetch(None);
        let snapshot = self.host.page.borrow_mut().snapshot(options)?;
        let refs_next = self.host.page.borrow().refs_next();
        Ok(SnapshotOutcome {
            url: snapshot.url,
            title: snapshot.title,
            generation: snapshot.generation,
            text: snapshot.text,
            tree: snapshot.tree,
            refs_next,
            page_errors: self.host.page_errors(),
            console: self.host.console_messages(),
        })
    }

    pub fn screenshot<F>(
        &mut self,
        annotate: bool,
        fetch: &mut F,
    ) -> Result<ScreenshotOutcome, ProtocolError>
    where
        F: FnMut(&str, &[(String, String)], &str, bool) -> FetchOutcome,
    {
        let mut fetch_image = |url: &str| -> Result<Vec<u8>, String> {
            match fetch(url, &[], "image", false) {
                FetchOutcome::Ready(resource) => {
                    if !(200..300).contains(&resource.status) {
                        return Err(format!(
                            "image fetch failed for {url}: http status {}",
                            resource.status
                        ));
                    }
                    Ok(resource.body)
                }
                FetchOutcome::Failed(message) => Err(message),
                FetchOutcome::Pending(_) => Err("unexpected deferred image fetch".to_owned()),
            }
        };
        let mut page = self.host.page.borrow_mut();
        let rendered = page.screenshot(annotate, &mut fetch_image)?;
        let url = page.url().to_owned();
        let title = page.title();
        let generation = page.generation();
        let refs_next = page.refs_next();
        drop(page);
        Ok(ScreenshotOutcome {
            url,
            title,
            generation,
            width: rendered.width,
            height: rendered.height,
            png: rendered.png,
            annotations: rendered.annotations,
            refs_next,
        })
    }

    fn ensure_isolate(&mut self) -> Result<u32, String> {
        let heap_max = self.settings.heap_max_bytes;
        if self.isolate.is_some() && self.heap_limit == heap_max {
            return Ok(self.page_create_us.unwrap_or(0));
        }
        self.host.clear_loader_modules();
        self.isolate = None;
        let started = Instant::now();
        let state = IsolateState::create(&self.host, heap_max)?;
        let elapsed_us = started.elapsed().as_micros().min(u32::MAX as u128) as u32;
        self.isolate = Some(state);
        self.heap_limit = heap_max;
        self.page_create_us = Some(elapsed_us.max(1));
        Ok(elapsed_us.max(1))
    }

    fn handle_termination(&mut self, signal: u8) {
        if let Some(state) = self.isolate.as_mut() {
            state.cancel_termination();
        }
        self.host.clear_loader_modules();
        self.isolate = None;
        self.host
            .record_error(termination_error(signal, self.settings.timeout_ms));
    }
}

pub(crate) fn validate_script_resource(
    resource: &FetchedResource,
    subject: &str,
    url: &str,
) -> Result<(), PageError> {
    if !(200..300).contains(&resource.status) {
        return Err(PageError::new(
            PageErrorKind::Network,
            format!(
                "{subject} fetch failed for {url}: http status {}",
                resource.status
            ),
        )
        .at(Some(url.to_owned()), None, None));
    }
    if resource.body.len() > MAX_SCRIPT_BYTES {
        return Err(PageError::new(
            PageErrorKind::Network,
            format!("{subject} exceeds {MAX_SCRIPT_BYTES} bytes: {url}"),
        )
        .at(Some(url.to_owned()), None, None));
    }
    Ok(())
}

fn internal_error(message: String) -> ProtocolError {
    ProtocolError::new(ErrorCode::Internal, message)
}
