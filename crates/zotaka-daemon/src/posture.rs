use std::fs;
use std::os::unix::fs::MetadataExt;

use serde::Serialize;

use crate::cgroup::CgroupRoot;

const LANDLOCK_CREATE_RULESET_VERSION: u32 = 1;
const SECCOMP_GET_ACTION_AVAIL: u32 = 2;

#[derive(Debug, Clone, Serialize)]
pub struct Posture {
    pub namespaces: bool,
    pub landlock_abi: Option<u32>,
    pub seccomp: bool,
    pub cgroup: bool,
    pub cgroup_root: Option<String>,
    pub sandbox_mode: String,
}

pub struct ProbeResult {
    pub posture: Posture,
    pub cgroup_root: Option<CgroupRoot>,
}

pub fn probe() -> ProbeResult {
    let namespaces = probe_namespaces();
    let landlock_abi = probe_landlock();
    let seccomp = probe_seccomp();
    let cgroup_root = CgroupRoot::discover();
    let cgroup = cgroup_root.is_some();
    let mut layers = Vec::new();
    if namespaces {
        layers.push("namespaces");
    }
    if landlock_abi.is_some() {
        layers.push("landlock");
    }
    if seccomp {
        layers.push("seccomp");
    }
    if cgroup {
        layers.push("cgroup");
    }
    let sandbox_mode = if layers.is_empty() {
        "none".to_owned()
    } else {
        layers.join("+")
    };
    ProbeResult {
        posture: Posture {
            namespaces,
            landlock_abi,
            seccomp,
            cgroup,
            cgroup_root: cgroup_root
                .as_ref()
                .map(|root| root.path().to_string_lossy().into_owned()),
            sandbox_mode,
        },
        cgroup_root,
    }
}

fn probe_namespaces() -> bool {
    let pid = unsafe { libc::fork() };
    if pid < 0 {
        return false;
    }
    if pid == 0 {
        let ok = unsafe { libc::unshare(libc::CLONE_NEWUSER) } == 0
            && unsafe { libc::unshare(libc::CLONE_NEWNET) } == 0
            && unsafe { libc::unshare(libc::CLONE_NEWPID) } == 0;
        unsafe { libc::_exit(if ok { 0 } else { 1 }) };
    }
    let mut status = 0;
    let waited = unsafe { libc::waitpid(pid, &mut status, 0) };
    waited == pid && libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0
}

fn probe_landlock() -> Option<u32> {
    let result = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            std::ptr::null::<u8>(),
            0usize,
            LANDLOCK_CREATE_RULESET_VERSION,
        )
    };
    if result > 0 {
        Some(result as u32)
    } else {
        None
    }
}

fn probe_seccomp() -> bool {
    let action: u32 = 0x0005_0000;
    let result = unsafe {
        libc::syscall(
            libc::SYS_seccomp,
            SECCOMP_GET_ACTION_AVAIL,
            0u32,
            &action as *const u32,
        )
    };
    result == 0
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkerProcPosture {
    pub pid: i32,
    pub ppid: i32,
    pub threads: u32,
    pub seccomp_mode: u32,
    pub no_new_privs: u32,
    pub nspid: Vec<u32>,
    pub pid_ns: u64,
    pub net_ns: u64,
    pub user_ns: u64,
    pub mnt_ns: u64,
    pub same_pid_ns_as_daemon: bool,
    pub same_net_ns_as_daemon: bool,
    pub same_user_ns_as_daemon: bool,
}

impl WorkerProcPosture {
    pub fn observe(pid: i32) -> Option<Self> {
        let status = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        let daemon_pid = std::process::id() as i32;
        let threads = fs::read_dir(format!("/proc/{pid}/task"))
            .map(|entries| entries.count() as u32)
            .unwrap_or(0);
        let ppid = status_value(&status, "PPid")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        let seccomp_mode = status_value(&status, "Seccomp")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        let no_new_privs = status_value(&status, "NoNewPrivs")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        let nspid = status_value(&status, "NSpid")
            .map(|value| {
                value
                    .split_whitespace()
                    .filter_map(|part| part.parse::<u32>().ok())
                    .collect()
            })
            .unwrap_or_default();
        let pid_ns = namespace_inode(pid, "pid");
        let net_ns = namespace_inode(pid, "net");
        let user_ns = namespace_inode(pid, "user");
        let mnt_ns = namespace_inode(pid, "mnt");
        Some(Self {
            pid,
            ppid,
            threads,
            seccomp_mode,
            no_new_privs,
            nspid,
            pid_ns,
            net_ns,
            user_ns,
            mnt_ns,
            same_pid_ns_as_daemon: pid_ns == namespace_inode(daemon_pid, "pid"),
            same_net_ns_as_daemon: net_ns == namespace_inode(daemon_pid, "net"),
            same_user_ns_as_daemon: user_ns == namespace_inode(daemon_pid, "user"),
        })
    }
}

fn status_value<'a>(status: &'a str, name: &str) -> Option<&'a str> {
    status.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key == name).then(|| value.trim())
    })
}

fn namespace_inode(pid: i32, namespace: &str) -> u64 {
    fs::symlink_metadata(format!("/proc/{pid}/ns/{namespace}"))
        .map(|metadata| metadata.ino())
        .unwrap_or(0)
}
