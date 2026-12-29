use std::cell::Cell;

use super::Host;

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
