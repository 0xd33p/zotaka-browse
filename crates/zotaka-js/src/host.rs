use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::AtomicU8;
use std::time::Instant;

use zotaka_core::Page;
use zotaka_protocol::{ConsoleLevel, ConsoleMessage, PageError, PageErrorKind};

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
            origin: Instant::now(),
        }
    }

    pub fn now_ms(&self) -> f64 {
        self.origin.elapsed().as_secs_f64() * 1000.0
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
