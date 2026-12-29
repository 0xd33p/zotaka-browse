mod landlock;
mod seccomp;

pub struct SandboxReport {
    pub landlock_abi: Option<u32>,
    pub seccomp_mode: u32,
}

pub fn confine_thread() {
    unsafe {
        libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
    }
    let _ = landlock::restrict();
    seccomp::install();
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
