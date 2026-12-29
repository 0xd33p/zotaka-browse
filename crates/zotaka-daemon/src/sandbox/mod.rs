mod fds;
mod process;

use std::ffi::CString;
use std::io::{self, BufReader};
use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use zotaka_protocol::worker::WORKER_PROTOCOL_VERSION;
use zotaka_protocol::worker_frame::read_frame;
use zotaka_protocol::{WorkerReady, WorkerResponse};

use crate::cgroup::{CgroupLeaf, CgroupRoot};
use crate::config::DaemonConfig;

use self::fds::{ChildFds, child_entry, cloexec_pipe, cloexec_socketpair, close_all, close_raw};
use self::process::{read_up_to, terminate_child, write_identity_maps};

pub use self::process::reap_child;

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);

pub struct RawSpawn {
    pub pid: i32,
    pub writer: UnixStream,
    pub reader: BufReader<UnixStream>,
    pub ready: WorkerReady,
    pub cgroup: Option<CgroupLeaf>,
}

pub fn spawn_worker(
    config: &DaemonConfig,
    cgroup_root: Option<&CgroupRoot>,
    namespaces: bool,
) -> Result<RawSpawn, String> {
    let worker_path = CString::new(config.worker_bin.to_string_lossy().as_bytes())
        .map_err(|_| "worker path contains NUL".to_owned())?;
    let environment = CString::new("ZOTAKA_WORKER=1").expect("static env");
    let argv = [worker_path.as_ptr(), std::ptr::null()];
    let envp = [environment.as_ptr(), std::ptr::null()];
    let sync_pipe = cloexec_pipe()?;
    let err_pipe = cloexec_pipe()?;
    let (sv_parent, sv_child) = cloexec_socketpair()?;
    let devnull = unsafe { libc::open(c"/dev/null".as_ptr(), libc::O_RDWR | libc::O_CLOEXEC) };
    if devnull < 0 {
        let error = io::Error::last_os_error();
        close_all(&[
            sync_pipe.0,
            sync_pipe.1,
            err_pipe.0,
            err_pipe.1,
            sv_parent,
            sv_child,
        ]);
        return Err(format!("cannot open /dev/null: {error}"));
    }
    let mut flags = libc::SIGCHLD;
    if namespaces {
        flags |= libc::CLONE_NEWUSER | libc::CLONE_NEWPID | libc::CLONE_NEWNET;
    }
    let pid = unsafe {
        libc::syscall(
            libc::SYS_clone,
            flags as libc::c_long,
            0usize as libc::c_long,
            0usize as libc::c_long,
            0usize as libc::c_long,
            0usize as libc::c_long,
        ) as i32
    };
    if pid < 0 {
        let error = io::Error::last_os_error();
        close_all(&[
            sync_pipe.0,
            sync_pipe.1,
            err_pipe.0,
            err_pipe.1,
            sv_parent,
            sv_child,
            devnull,
        ]);
        return Err(format!("clone failed: {error}"));
    }
    if pid == 0 {
        let fds = ChildFds {
            sv_child,
            sv_parent,
            sync_read: sync_pipe.0,
            sync_write: sync_pipe.1,
            err_write: err_pipe.1,
            err_read: err_pipe.0,
            devnull,
        };
        unsafe {
            child_entry(fds, argv.as_ptr(), envp.as_ptr());
        }
    }
    close_raw(sv_child);
    close_raw(sync_pipe.0);
    close_raw(err_pipe.1);
    close_raw(devnull);
    let sv_parent = unsafe { OwnedFd::from_raw_fd(sv_parent) };
    let sync_write = unsafe { OwnedFd::from_raw_fd(sync_pipe.1) };
    let err_read = unsafe { OwnedFd::from_raw_fd(err_pipe.0) };
    finish_parent_setup(
        pid,
        sv_parent,
        sync_write,
        err_read,
        namespaces,
        config,
        cgroup_root,
    )
}

fn finish_parent_setup(
    pid: i32,
    sv_parent: OwnedFd,
    sync_write: OwnedFd,
    err_read: OwnedFd,
    namespaces: bool,
    config: &DaemonConfig,
    cgroup_root: Option<&CgroupRoot>,
) -> Result<RawSpawn, String> {
    if namespaces && let Err(error) = write_identity_maps(pid) {
        terminate_child(pid, None);
        return Err(error);
    }
    let cgroup = match cgroup_root {
        Some(root) => match root.create_leaf(
            std::process::id() as i32,
            pid,
            config.memory_max_bytes,
            config.pids_max,
        ) {
            Some(leaf) => Some(leaf),
            None => {
                terminate_child(pid, None);
                return Err("failed to create worker cgroup".to_owned());
            }
        },
        None => None,
    };
    let go = [1u8; 1];
    let written = unsafe {
        libc::write(
            sync_write.as_raw_fd(),
            go.as_ptr() as *const libc::c_void,
            1,
        )
    };
    drop(sync_write);
    if written != 1 {
        terminate_child(pid, cgroup);
        return Err("failed to release worker from spawn gate".to_owned());
    }
    let mut exec_error = [0u8; 4];
    let read = read_up_to(err_read.as_raw_fd(), &mut exec_error);
    drop(err_read);
    if read > 0 {
        let errno = i32::from_ne_bytes(exec_error);
        terminate_child(pid, cgroup);
        return Err(format!(
            "worker exec failed: {}",
            io::Error::from_raw_os_error(errno)
        ));
    }
    let writer = unsafe { UnixStream::from_raw_fd(sv_parent.into_raw_fd()) };
    let _ = writer.set_read_timeout(Some(HANDSHAKE_TIMEOUT));
    let _ = writer.set_write_timeout(Some(HANDSHAKE_TIMEOUT));
    let reader_stream = match writer.try_clone() {
        Ok(stream) => stream,
        Err(error) => {
            terminate_child(pid, cgroup);
            return Err(format!("failed to clone worker socket: {error}"));
        }
    };
    let mut reader = BufReader::new(reader_stream);
    let ready = match read_frame::<_, WorkerResponse>(&mut reader) {
        Ok(WorkerResponse::Ready(ready)) => ready,
        Ok(other) => {
            terminate_child(pid, cgroup);
            return Err(format!("unexpected worker handshake: {other:?}"));
        }
        Err(error) => {
            terminate_child(pid, cgroup);
            return Err(format!("worker handshake failed: {}", error.message()));
        }
    };
    if ready.protocol_version != WORKER_PROTOCOL_VERSION {
        terminate_child(pid, cgroup);
        return Err(format!(
            "worker protocol version {} is not supported",
            ready.protocol_version
        ));
    }
    Ok(RawSpawn {
        pid,
        writer,
        reader,
        ready,
        cgroup,
    })
}
