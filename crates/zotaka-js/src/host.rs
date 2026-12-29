use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicU8;
use std::time::Instant;

use zotaka_core::Page;
use zotaka_protocol::{
    ConsoleLevel, ConsoleMessage, PageError, PageErrorKind, sanitize_request_headers,
};

use crate::engine::{FetchedResource, MAX_FETCH_REQUESTS};
use crate::importmap::ImportMap;

pub const SIGNAL_NONE: u8 = 0;
pub const SIGNAL_TIMEOUT: u8 = 1;
pub const SIGNAL_HEAP: u8 = 2;

pub const CONSOLE_RETENTION_LIMIT: usize = 100;

pub type FetchCall =
    unsafe fn(*mut (), &str, &[(String, String)]) -> Result<FetchedResource, String>;

#[derive(Clone, Copy)]
pub struct FetchBridge {
    data: *mut (),
    call: FetchCall,
}

impl FetchBridge {
    pub fn new<F>(fetch: &mut F) -> Self
    where
        F: FnMut(&str, &[(String, String)]) -> Result<FetchedResource, String>,
    {
        Self {
            data: fetch as *mut F as *mut (),
            call: call_fetch::<F>,
        }
    }
}

unsafe fn call_fetch<F>(
    data: *mut (),
    url: &str,
    headers: &[(String, String)],
) -> Result<FetchedResource, String>
where
    F: FnMut(&str, &[(String, String)]) -> Result<FetchedResource, String>,
{
    let fetch = unsafe { &mut *(data as *mut F) };
    fetch(url, headers)
}

#[derive(Default)]
pub struct ModuleState {
    pub modules: HashMap<String, v8::Global<v8::Module>>,
    pub module_hashes: HashMap<i32, String>,
    pub module_meta: HashMap<String, String>,
    pub import_map: ImportMap,
    pub module_count: usize,
    pub fetch_requests: usize,
    pub pending_rejections: HashMap<i32, PageError>,
}

pub struct Host {
    pub page: RefCell<Page>,
    pub errors: RefCell<Vec<PageError>>,
    pub console: RefCell<Vec<ConsoleMessage>>,
    pub signal: Arc<AtomicU8>,
    pub snapshot_loaded: Cell<bool>,
    pub loader: RefCell<ModuleState>,
    fetch: Cell<Option<FetchBridge>>,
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
            loader: RefCell::new(ModuleState::default()),
            fetch: Cell::new(None),
            origin: Instant::now(),
        }
    }

    pub fn now_ms(&self) -> f64 {
        self.origin.elapsed().as_secs_f64() * 1000.0
    }

    pub fn set_fetch(&self, fetch: Option<FetchBridge>) {
        self.fetch.set(fetch);
    }

    pub fn clear_loader_modules(&self) {
        let mut loader = self.loader.borrow_mut();
        loader.modules.clear();
        loader.module_hashes.clear();
        loader.module_meta.clear();
        loader.pending_rejections.clear();
    }

    pub fn reset_navigation(&self) {
        let mut loader = self.loader.borrow_mut();
        loader.modules.clear();
        loader.module_hashes.clear();
        loader.module_meta.clear();
        loader.pending_rejections.clear();
        loader.import_map = ImportMap::default();
        loader.module_count = 0;
        loader.fetch_requests = 0;
    }

    pub fn fetch_resource(
        &self,
        url: &str,
        headers: &[(String, String)],
    ) -> Result<FetchedResource, String> {
        let Some(bridge) = self.fetch.get() else {
            return Err("network access is unavailable".to_owned());
        };
        let headers = sanitize_request_headers(headers);
        unsafe { (bridge.call)(bridge.data, url, &headers) }
    }

    pub fn web_fetch(
        &self,
        url: &str,
        headers: &[(String, String)],
    ) -> Result<FetchedResource, String> {
        {
            let mut loader = self.loader.borrow_mut();
            if loader.fetch_requests >= MAX_FETCH_REQUESTS {
                return Err(format!(
                    "fetch request limit exceeded: {MAX_FETCH_REQUESTS} per navigation"
                ));
            }
            loader.fetch_requests += 1;
        }
        self.fetch_resource(url, headers)
    }

    pub fn resolve_module(&self, specifier: &str, referrer: &str) -> Result<String, String> {
        self.loader.borrow().import_map.resolve(specifier, referrer)
    }

    pub fn record_pending_rejection(&self, promise_hash: i32, error: PageError) {
        self.loader
            .borrow_mut()
            .pending_rejections
            .insert(promise_hash, error);
    }

    pub fn remove_pending_rejection(&self, promise_hash: i32) {
        self.loader
            .borrow_mut()
            .pending_rejections
            .remove(&promise_hash);
    }

    pub fn commit_pending_rejections(&self) {
        let pending: Vec<PageError> = {
            let mut loader = self.loader.borrow_mut();
            if loader.pending_rejections.is_empty() {
                return;
            }
            loader
                .pending_rejections
                .drain()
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

thread_local! {
    static CURRENT_HOST: Cell<*const Host> = const { Cell::new(std::ptr::null()) };
}

pub fn with_host<R>(callback: impl FnOnce(&Host) -> R) -> R {
    CURRENT_HOST.with(|cell| {
        let pointer = cell.get();
        assert!(
            !pointer.is_null(),
            "native binding called outside a page host"
        );
        let host = unsafe { &*pointer };
        callback(host)
    })
}

pub fn try_with_host<R>(callback: impl FnOnce(&Host) -> R) -> Option<R> {
    CURRENT_HOST.with(|cell| {
        let pointer = cell.get();
        if pointer.is_null() {
            None
        } else {
            let host = unsafe { &*pointer };
            Some(callback(host))
        }
    })
}

pub struct HostGuard {
    previous: *const Host,
}

impl HostGuard {
    pub fn enter(host: &Host) -> Self {
        let previous = CURRENT_HOST.with(|cell| {
            let previous = cell.get();
            cell.set(host as *const Host);
            previous
        });
        Self { previous }
    }
}

impl Drop for HostGuard {
    fn drop(&mut self) {
        CURRENT_HOST.with(|cell| cell.set(self.previous));
    }
}
