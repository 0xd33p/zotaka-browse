use std::sync::atomic::{AtomicBool, Ordering};

mod landlock;
mod seccomp;

static THREAD_CONFINE_FAILED: AtomicBool = AtomicBool::new(false);

pub struct SandboxReport {
    pub landlock_abi: Option<u32>,
    pub seccomp_mode: u32,
}

pub fn confine_thread() -> bool {
    unsafe {
        libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
    }
    let landlock_available = landlock::abi().is_some();
    let restricted = landlock::restrict();
    let seccomp_installed = seccomp::install();
    let ok = seccomp_installed && (!landlock_available || restricted.is_some());
    if !ok {
        THREAD_CONFINE_FAILED.store(true, Ordering::SeqCst);
    }
    ok
}

pub fn thread_confine_failed() -> bool {
    THREAD_CONFINE_FAILED.load(Ordering::SeqCst)
}

pub fn apply() -> SandboxReport {
    unsafe {
        libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
    }
    let landlock_abi = landlock::restrict();
    seccomp::install();
    let seccomp_mode = unsafe { libc::prctl(libc::PR_GET_SECCOMP, 0, 0, 0, 0) }.max(0) as u32;
    SandboxReport {
        landlock_abi,
        seccomp_mode,
    }
}
