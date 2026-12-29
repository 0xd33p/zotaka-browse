use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

pub const MEMORY_GROWTH_LIMIT_BYTES: u64 = 8 * 1024 * 1024;
pub const STEADY_STATE_GROWTH_LIMIT_BYTES: u64 = 1024 * 1024;
pub const SESSION_PSS_BUDGET_BYTES: u64 = 30 * 1024 * 1024;

pub struct SoakDaemon {
    child: Child,
    socket: PathBuf,
    stopped: bool,
}

impl SoakDaemon {
    pub fn start(socket: PathBuf) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_zotakad"))
            .arg("--socket")
            .arg(&socket)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn zotakad");
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if UnixStream::connect(&socket).is_ok() {
                return Self {
                    child,
                    socket,
                    stopped: false,
                };
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = child.kill();
        let _ = child.wait();
        panic!("zotakad did not become ready at {}", socket.display());
    }

    pub fn pid(&self) -> i32 {
        self.child.id() as i32
    }

    fn send(&self, payload: Value) -> Value {
        let mut stream = UnixStream::connect(&self.socket).expect("connect daemon");
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .expect("read timeout");
        let mut bytes = serde_json::to_vec(&payload).expect("encode request");
        bytes.push(b'\n');
        stream.write_all(&bytes).expect("write request");
        stream.flush().expect("flush request");
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).expect("read reply");
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("bad reply {line:?}: {error}"))
    }

    pub fn result(&self, payload: Value) -> Value {
        let reply = self.send(payload);
        assert_eq!(reply["ok"], true, "request failed: {reply}");
        reply["result"].clone()
    }

    pub fn shutdown(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        if let Ok(mut stream) = UnixStream::connect(&self.socket) {
            let _ = stream.write_all(b"{\"verb\":\"daemon.stop\"}\n");
            let _ = stream.flush();
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for SoakDaemon {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub fn settle_pool(daemon: &SoakDaemon, warm_target: usize) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let status = daemon.result(json!({ "verb": "daemon.status" }));
        let warm = status["pool"]["warm_spares"].as_u64().unwrap_or(0) as usize;
        let children = child_pids(daemon.pid()).len();
        if warm == warm_target && children == warm_target {
            return;
        }
        if Instant::now() >= deadline {
            panic!("pool did not settle: warm={warm} children={children} target={warm_target}");
        }
        thread::sleep(Duration::from_millis(10));
    }
}

pub fn total_pss_bytes(daemon_pid: i32, expected_children: usize) -> u64 {
    let mut total = read_pss_bytes(daemon_pid).unwrap_or(0);
    let children = child_pids(daemon_pid);
    assert_eq!(
        children.len(),
        expected_children,
        "unexpected child processes: {children:?}"
    );
    for pid in children {
        total += read_pss_bytes(pid).unwrap_or(0);
    }
    total
}

pub fn read_pss_bytes(pid: i32) -> Option<u64> {
    let contents = fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()?;
    contents.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let key = parts.next()?;
        if key != "Pss:" {
            return None;
        }
        let kilobytes: u64 = parts.next()?.parse().ok()?;
        Some(kilobytes * 1024)
    })
}

pub fn child_pids(parent_pid: i32) -> Vec<i32> {
    let mut children = Vec::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return children;
    };
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Ok(pid) = name.parse::<i32>() else {
            continue;
        };
        let Ok(status) = fs::read_to_string(format!("/proc/{pid}/status")) else {
            continue;
        };
        let ppid = status.lines().find_map(|line| {
            line.strip_prefix("PPid:")
                .map(|value| value.trim().parse::<i32>().ok())
                .unwrap_or(None)
        });
        let zombie = status
            .lines()
            .any(|line| line.starts_with("State:") && line.contains('Z'));
        if ppid == Some(parent_pid) && !zombie {
            children.push(pid);
        }
    }
    children
}

pub fn leftover_cgroups(status: &Value, daemon_pid: i32) -> usize {
    let Some(root) = status["posture"]["cgroup_root"].as_str() else {
        return 0;
    };
    let Ok(entries) = fs::read_dir(Path::new(root)) else {
        return 0;
    };
    let prefix = format!("zotaka-{daemon_pid}-");
    entries
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(&prefix))
        })
        .count()
}

pub fn percentile(samples: &[u64], percentile: usize) -> u64 {
    if samples.is_empty() {
        return 0;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let rank = (sorted.len() * percentile).div_ceil(100);
    sorted[rank.saturating_sub(1).min(sorted.len() - 1)]
}
