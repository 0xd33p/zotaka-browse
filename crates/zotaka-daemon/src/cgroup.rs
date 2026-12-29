use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

const CGROUP_MOUNT: &str = "/sys/fs/cgroup";
static LEAF_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct CgroupRoot {
    path: PathBuf,
}

impl CgroupRoot {
    pub fn discover() -> Option<Self> {
        let content = fs::read_to_string("/proc/self/cgroup").ok()?;
        let relative = content
            .lines()
            .find_map(|line| line.strip_prefix("0::"))?
            .trim()
            .to_owned();
        let mount = Path::new(CGROUP_MOUNT);
        let mut candidate = mount.join(relative.trim_start_matches('/'));
        loop {
            if has_memory_and_pids(&candidate) && probe_leaf(&candidate) {
                cleanup_stale_leaves(&candidate);
                return Some(Self { path: candidate });
            }
            if candidate == mount || !candidate.pop() {
                return None;
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn create_leaf(
        &self,
        owner_pid: i32,
        worker_pid: i32,
        memory_max_bytes: u64,
        pids_max: u32,
    ) -> Option<CgroupLeaf> {
        let sequence = LEAF_COUNTER.fetch_add(1, Ordering::SeqCst) + 1;
        let path = self.path.join(format!("zotaka-{owner_pid}-{sequence}"));
        if fs::create_dir(&path).is_err() {
            return None;
        }
        if let Err(()) = apply_limits(&path, memory_max_bytes, pids_max, worker_pid) {
            let _ = fs::remove_dir(&path);
            return None;
        }
        Some(CgroupLeaf { path })
    }
}

fn apply_limits(
    path: &Path,
    memory_max_bytes: u64,
    pids_max: u32,
    worker_pid: i32,
) -> Result<(), ()> {
    if memory_max_bytes > 0 {
        fs::write(path.join("memory.max"), memory_max_bytes.to_string()).map_err(|_| ())?;
        let _ = fs::write(path.join("memory.swap.max"), "0");
    }
    if pids_max > 0 {
        fs::write(path.join("pids.max"), pids_max.to_string()).map_err(|_| ())?;
    }
    fs::write(path.join("cgroup.procs"), worker_pid.to_string()).map_err(|_| ())
}

fn cleanup_stale_leaves(directory: &Path) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(rest) = name.strip_prefix("zotaka-") else {
            continue;
        };
        let Some(owner) = rest
            .split('-')
            .next()
            .and_then(|part| part.parse::<i32>().ok())
        else {
            continue;
        };
        if owner == std::process::id() as i32 || process_alive(owner) {
            continue;
        }
        let path = entry.path();
        let empty = fs::read_to_string(path.join("cgroup.procs"))
            .map(|contents| contents.trim().is_empty())
            .unwrap_or(false);
        if empty {
            let _ = fs::remove_dir(&path);
        }
    }
}

fn process_alive(pid: i32) -> bool {
    unsafe {
        libc::kill(pid, 0) == 0
            || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
}

fn has_memory_and_pids(directory: &Path) -> bool {
    let Ok(controllers) = fs::read_to_string(directory.join("cgroup.controllers")) else {
        return false;
    };
    let names: Vec<&str> = controllers.split_whitespace().collect();
    names.contains(&"memory") && names.contains(&"pids")
}

fn probe_leaf(directory: &Path) -> bool {
    let sequence = LEAF_COUNTER.fetch_add(1, Ordering::SeqCst) + 1;
    let path = directory.join(format!("zotaka-probe-{}-{sequence}", std::process::id()));
    if fs::create_dir(&path).is_err() {
        return false;
    }
    let writable = fs::write(path.join("memory.max"), "64M").is_ok()
        && fs::write(path.join("pids.max"), "8").is_ok();
    let _ = fs::remove_dir(&path);
    writable
}

#[derive(Debug)]
pub struct CgroupLeaf {
    path: PathBuf,
}

impl CgroupLeaf {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn oom_kills(&self) -> u64 {
        let Ok(contents) = fs::read_to_string(self.path.join("memory.events")) else {
            return 0;
        };
        contents
            .lines()
            .find_map(|line| {
                let mut parts = line.split_whitespace();
                let key = parts.next()?;
                let value = parts.next()?;
                (key == "oom_kill").then(|| value.parse().ok()).flatten()
            })
            .unwrap_or(0)
    }

    pub fn remove(&self) {
        for attempt in 0..20 {
            if fs::remove_dir(&self.path).is_ok() {
                return;
            }
            if attempt < 19 {
                thread::sleep(Duration::from_millis(5));
            }
        }
        let _ = fs::remove_dir(&self.path);
    }
}
