pub struct ProbeReport {
    pub open_denied: bool,
    pub fork_denied: bool,
    pub socket_denied: bool,
    pub exec_denied: bool,
}

pub fn run() -> ProbeReport {
    ProbeReport {
        open_denied: open_denied(b"/etc/passwd\0"),
        fork_denied: fork_denied(),
        socket_denied: socket_denied(),
        exec_denied: exec_denied(),
    }
}

fn open_denied(path: &[u8]) -> bool {
    let descriptor = unsafe { libc::open(path.as_ptr() as *const libc::c_char, libc::O_RDONLY) };
    if descriptor >= 0 {
        unsafe {
            libc::close(descriptor);
        }
        false
    } else {
        errno() == libc::EACCES
    }
}

fn fork_denied() -> bool {
    let result = unsafe { libc::fork() };
    if result < 0 {
        return errno() == libc::EPERM;
    }
    if result == 0 {
        unsafe { libc::_exit(0) };
    }
    let mut status = 0;
    unsafe {
        libc::waitpid(result, &mut status, 0);
    }
    false
}

fn socket_denied() -> bool {
    let descriptor = unsafe {
        libc::socket(
            libc::AF_INET,
            libc::SOCK_STREAM,
            libc::IPPROTO_TCP,
        )
    };
    if descriptor >= 0 {
        unsafe {
            libc::close(descriptor);
        }
        false
    } else {
        errno() == libc::EPERM
    }
}

fn exec_denied() -> bool {
    let path = b"/bin/true\0";
    let argv0 = b"true\0";
    let argv = [argv0.as_ptr() as *const libc::c_char, std::ptr::null()];
    let env = [std::ptr::null::<libc::c_char>()];
    let result = unsafe {
        libc::execve(
            path.as_ptr() as *const libc::c_char,
            argv.as_ptr(),
            env.as_ptr(),
        )
    };
    result < 0 && errno() == libc::EPERM
}

fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}
