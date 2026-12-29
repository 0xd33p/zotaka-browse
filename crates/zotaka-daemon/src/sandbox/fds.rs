use std::io;
use std::os::fd::RawFd;

pub fn cloexec_pipe() -> Result<(RawFd, RawFd), String> {
    let mut fds = [0i32; 2];
    let result = unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) };
    if result < 0 {
        return Err(format!("pipe2 failed: {}", io::Error::last_os_error()));
    }
    let read = move_high(fds[0])?;
    let write = move_high(fds[1])?;
    Ok((read, write))
}

pub fn cloexec_socketpair() -> Result<(RawFd, RawFd), String> {
    let mut fds = [0i32; 2];
    let result = unsafe {
        libc::socketpair(
            libc::AF_UNIX,
            libc::SOCK_STREAM | libc::SOCK_CLOEXEC,
            0,
            fds.as_mut_ptr(),
        )
    };
    if result < 0 {
        return Err(format!("socketpair failed: {}", io::Error::last_os_error()));
    }
    let parent = move_high(fds[0])?;
    let child = move_high(fds[1])?;
    Ok((parent, child))
}

fn move_high(fd: RawFd) -> Result<RawFd, String> {
    let high = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 10) };
    if high < 0 {
        let error = io::Error::last_os_error();
        unsafe {
            libc::close(fd);
        }
        return Err(format!("fd relocation failed: {error}"));
    }
    unsafe {
        libc::close(fd);
    }
    Ok(high)
}

pub fn close_all(fds: &[RawFd]) {
    for fd in fds {
        close_raw(*fd);
    }
}

pub fn close_raw(fd: RawFd) {
    if fd >= 0 {
        unsafe {
            libc::close(fd);
        }
    }
}

#[derive(Clone, Copy)]
pub struct ChildFds {
    pub sv_child: RawFd,
    pub sv_parent: RawFd,
    pub sync_read: RawFd,
    pub sync_write: RawFd,
    pub err_write: RawFd,
    pub err_read: RawFd,
    pub devnull: RawFd,
}

pub unsafe fn child_entry(
    fds: ChildFds,
    argv: *const *const libc::c_char,
    envp: *const *const libc::c_char,
) -> ! {
    unsafe {
        libc::dup2(fds.devnull, 0);
        libc::dup2(fds.devnull, 1);
        if fds.devnull > 2 {
            libc::close(fds.devnull);
        }
        libc::close(fds.sv_parent);
        libc::close(fds.sync_write);
        libc::close(fds.err_read);
        let mut gate = [0u8; 1];
        if libc::read(fds.sync_read, gate.as_mut_ptr() as *mut libc::c_void, 1) != 1 {
            libc::_exit(124);
        }
        libc::close(fds.sync_read);
        if libc::dup2(fds.sv_child, 3) < 0 {
            libc::_exit(125);
        }
        libc::fcntl(3, libc::F_SETFD, 0);
        if fds.sv_child != 3 {
            libc::close(fds.sv_child);
        }
        libc::execve(*argv, argv, envp);
        let errno = *libc::__errno_location();
        libc::write(
            fds.err_write,
            &errno as *const i32 as *const libc::c_void,
            4,
        );
        libc::_exit(127);
    }
}
