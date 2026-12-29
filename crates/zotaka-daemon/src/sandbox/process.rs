use std::fs;
use std::os::fd::RawFd;

use crate::cgroup::CgroupLeaf;

pub fn write_identity_maps(pid: i32) -> Result<(), String> {
    let uid = unsafe { libc::getuid() };
    let gid = unsafe { libc::getgid() };
    let _ = fs::write(format!("/proc/{pid}/setgroups"), "deny");
    fs::write(format!("/proc/{pid}/uid_map"), format!("0 {uid} 1\n"))
        .map_err(|error| format!("uid_map failed: {error}"))?;
    fs::write(format!("/proc/{pid}/gid_map"), format!("0 {gid} 1\n"))
        .map_err(|error| format!("gid_map failed: {error}"))?;
    Ok(())
}

pub fn read_up_to(fd: RawFd, buffer: &mut [u8; 4]) -> usize {
    let mut total = 0;
    while total < buffer.len() {
        let read = unsafe {
            libc::read(
                fd,
                buffer[total..].as_mut_ptr() as *mut libc::c_void,
                buffer.len() - total,
            )
        };
        if read <= 0 {
            break;
        }
        total += read as usize;
    }
    total
}

pub fn terminate_child(pid: i32, cgroup: Option<CgroupLeaf>) {
    unsafe {
        libc::kill(pid, libc::SIGKILL);
    }
    reap_child(pid);
    if let Some(leaf) = cgroup {
        leaf.remove();
    }
}

pub fn reap_child(pid: i32) {
    let mut status = 0;
    loop {
        let waited = unsafe { libc::waitpid(pid, &mut status, 0) };
        if waited == pid || waited < 0 {
            return;
        }
    }
}
