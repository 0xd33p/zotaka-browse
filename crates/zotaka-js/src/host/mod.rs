use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::AtomicU8;
use std::time::Instant;

use zotaka_core::Page;
use zotaka_protocol::{
    ConsoleLevel, ConsoleMessage, PageError, PageErrorKind, SessionOp, SessionReply,
    sanitize_request_headers,
};

use crate::importmap::ImportMap;

mod context;
mod loader;

pub use context::{HostGuard, try_with_host, with_host};
pub use loader::{
    FetchBridge, FetchOutcome, FetchedResource, LoaderState, MAX_FETCH_REQUESTS, MAX_MODULES,
    SessionBridge, WebRequest,
};

pub const SIGNAL_NONE: u8 = 0;
pub const SIGNAL_TIMEOUT: u8 = 1;
pub const SIGNAL_HEAP: u8 = 2;

pub const CONSOLE_RETENTION_LIMIT: usize = 100;

pub struct Host {
    pub page: RefCell<Page>,
    pub errors: RefCell<Vec<PageError>>,
    pub console: RefCell<Vec<ConsoleMessage>>,
    pub signal: Arc<AtomicU8>,
    pub snapshot_loaded: Cell<bool>,
    pub loader: RefCell<LoaderState>,
    fetch_requests: Cell<usize>,
    pending_rejections: RefCell<Vec<(i32, PageError)>>,
    fetch: Cell<Option<FetchBridge>>,
    defer_fetch: Cell<bool>,
    session: Cell<Option<SessionBridge>>,
    reload_requested: Cell<bool>,
    origin: Instant,
}

impl Host {
    pub fn new(page: Page) -> Self {
        Self {
            page: RefCell::new(page),
            errors: RefCell::new(Vec::new()),
            console: RefCell::new(Vec::new()),
            signal: Arc::new(AtomicU8::new(SIGNAL_NONE)),
            snapshot_loaded: Cell::new(false),
            loader: RefCell::new(LoaderState::default()),
            fetch_requests: Cell::new(0),
            pending_rejections: RefCell::new(Vec::new()),
            fetch: Cell::new(None),
            defer_fetch: Cell::new(false),
            session: Cell::new(None),
            reload_requested: Cell::new(false),
            origin: Instant::now(),
        }
    }

    pub fn now_ms(&self) -> f64 {
        self.origin.elapsed().as_secs_f64() * 1000.0
    }

    pub fn set_fetch(&self, fetch: Option<FetchBridge>) {
        self.fetch.set(fetch);
    }

    pub fn set_session(&self, session: Option<SessionBridge>) {
        self.session.set(session);
    }

    pub fn set_defer_fetch(&self, defer: bool) {
        self.defer_fetch.set(defer);
    }

    pub fn session_call(&self, op: SessionOp) -> SessionReply {
        match self.session.get() {
            Some(bridge) => bridge.invoke(op),
            None => SessionReply::Error("session state is unavailable".to_owned()),
        }
    }

    pub fn request_reload(&self) {
        self.reload_requested.set(true);
    }

    pub fn take_reload_request(&self) -> bool {
        self.reload_requested.replace(false)
    }

    pub fn clear_loader_modules(&self) {
        let mut loader = self.loader.borrow_mut();
        loader.modules.clear();
        loader.module_hashes.clear();
        loader.module_meta.clear();
        loader.module_failures.clear();
        drop(loader);
        self.pending_rejections.borrow_mut().clear();
    }

    pub fn reset_navigation(&self) {
        self.clear_loader_modules();
        let mut loader = self.loader.borrow_mut();
        loader.import_map = ImportMap::default();
        loader.module_attempts = 0;
        self.fetch_requests.set(0);
        self.reload_requested.set(false);
    }

    pub fn fetch_resource(
        &self,
        url: &str,
        headers: &[(String, String)],
        kind: &str,
    ) -> Result<FetchedResource, String> {
        let request = WebRequest {
            url: url.to_owned(),
            headers: headers.to_vec(),
            kind: kind.to_owned(),
            defer: false,
            method: zotaka_protocol::NavigationMethod::Get,
            body: None,
            content_type: None,
            parts: Vec::new(),
        };
        match self.invoke_fetch(request) {
            FetchOutcome::Ready(resource) => Ok(resource),
            FetchOutcome::Failed(message) => Err(message),
            FetchOutcome::Pending(_) => Err("unexpected deferred fetch".to_owned()),
        }
    }

    pub fn web_fetch(&self, request: WebRequest) -> FetchOutcome {
        let requests = self.fetch_requests.get();
        if requests >= MAX_FETCH_REQUESTS {
            return FetchOutcome::Failed(format!(
                "fetch request limit exceeded: {MAX_FETCH_REQUESTS} per navigation"
            ));
        }
        self.fetch_requests.set(requests + 1);
        self.invoke_fetch(request)
    }

    fn invoke_fetch(&self, mut request: WebRequest) -> FetchOutcome {
        let Some(bridge) = self.fetch.get() else {
            return FetchOutcome::Failed("network access is unavailable".to_owned());
        };
        request.headers = sanitize_request_headers(&request.headers);
        request.defer = self.defer_fetch.get() && request.kind == "fetch";
        bridge.invoke(request)
    }

    pub fn reserve_module_attempt(&self, module_url: &str) -> Result<(), PageError> {
        let mut loader = self.loader.borrow_mut();
        if loader.module_attempts >= MAX_MODULES {
            return Err(PageError::new(
                PageErrorKind::Network,
                format!("module limit exceeded: {} per navigation", MAX_MODULES),
            )
            .at(Some(module_url.to_owned()), None, None));
        }
        loader.module_attempts += 1;
        Ok(())
    }

    pub fn cached_module_failure(&self, module_url: &str) -> Option<PageError> {
        self.loader
            .borrow()
            .module_failures
            .get(module_url)
            .cloned()
    }

    pub fn cache_module_failure(&self, module_url: &str, error: &PageError) {
        self.loader
            .borrow_mut()
            .module_failures
            .insert(module_url.to_owned(), error.clone());
    }

    pub fn resolve_module(&self, specifier: &str, referrer: &str) -> Result<String, String> {
        self.loader.borrow().import_map.resolve(specifier, referrer)
    }

    pub fn record_pending_rejection(&self, promise_hash: i32, error: PageError) {
        let mut pending = self.pending_rejections.borrow_mut();
        if let Some(entry) = pending.iter_mut().find(|(hash, _)| *hash == promise_hash) {
            entry.1 = error;
        } else {
            pending.push((promise_hash, error));
        }
    }

    pub fn remove_pending_rejection(&self, promise_hash: i32) {
        self.pending_rejections
            .borrow_mut()
            .retain(|(hash, _)| *hash != promise_hash);
    }

    pub fn commit_pending_rejections(&self) {
        let pending: Vec<PageError> = {
            let mut pending = self.pending_rejections.borrow_mut();
            if pending.is_empty() {
                return;
            }
            std::mem::take(&mut *pending)
                .into_iter()
                .map(|(_, error)| error)
                .collect()
        };
        for error in pending {
            self.record_error(error);
        }
    }

    pub fn record_error(&self, error: PageError) {
        self.errors.borrow_mut().push(error);
    }

    pub fn record_network_error(&self, message: String, source: String) {
        self.record_error(PageError::new(PageErrorKind::Network, message).at(
            Some(source),
            None,
            None,
        ));
    }

    pub fn record_console(&self, level: ConsoleLevel, message: String) {
        let mut console = self.console.borrow_mut();
        if console.len() < CONSOLE_RETENTION_LIMIT {
            console.push(ConsoleMessage { level, message });
        }
    }

    pub fn page_errors(&self) -> Vec<PageError> {
        self.errors.borrow().clone()
    }

    pub fn console_messages(&self) -> Vec<ConsoleMessage> {
        self.console.borrow().clone()
    }

    pub fn clear_activity(&self) {
        self.errors.borrow_mut().clear();
        self.console.borrow_mut().clear();
        self.signal
            .store(SIGNAL_NONE, std::sync::atomic::Ordering::SeqCst);
    }
}
