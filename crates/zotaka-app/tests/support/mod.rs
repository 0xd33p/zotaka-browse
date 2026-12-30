use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
use tempfile::TempDir;
use zotaka_app::client::Client;
use zotaka_protocol::{Request, SnapshotResult, verbs};

mod server;

pub use server::FixtureServer;

pub fn daemon_binary() -> PathBuf {
    if let Some(path) = std::env::var_os("ZOTAKA_DAEMON_BIN") {
        return PathBuf::from(path);
    }
    let app = PathBuf::from(env!("CARGO_BIN_EXE_zotaka-app"));
    let sibling = app.parent().expect("app binary directory").join("zotakad");
    assert!(
        sibling.is_file(),
        "zotakad not found at {}; run cargo test --all-features from the workspace root",
        sibling.display()
    );
    sibling
}

pub struct Daemon {
    child: Child,
    socket_path: PathBuf,
    _dir: TempDir,
}

impl Daemon {
    pub fn start() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let socket_path = dir.path().join("zotakad.sock");
        let mut child = Command::new(daemon_binary())
            .arg("--socket")
            .arg(&socket_path)
            .env_remove("ZOTAKA_WORKER_BIN")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn zotakad");
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if std::os::unix::net::UnixStream::connect(&socket_path).is_ok() {
                return Self {
                    child,
                    socket_path,
                    _dir: dir,
                };
            }
            if let Ok(Some(status)) = child.try_wait() {
                panic!("zotakad exited early with {status}");
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("zotakad did not become ready at {}", socket_path.display());
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    pub fn client(&self) -> Client {
        Client::new(self.socket_path.clone())
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_some() {
            return;
        }
        let _ = self.client().send(&Request::bare(verbs::DAEMON_STOP));
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if self.child.try_wait().ok().flatten().is_some() {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn wait_until(timeout: Duration, mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if check() {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    false
}

pub fn snapshot(client: &Client, session: &str) -> SnapshotResult {
    client
        .result(Request::new(
            verbs::SNAPSHOT,
            Some(session.to_owned()),
            Value::Null,
        ))
        .expect("snapshot result")
}

pub fn geometry_snapshot(client: &Client, session: &str) -> SnapshotResult {
    client
        .result(Request::new(
            verbs::SNAPSHOT,
            Some(session.to_owned()),
            serde_json::json!({ "geometry": true }),
        ))
        .expect("snapshot result")
}

pub fn session_status(client: &Client, session: &str) -> Value {
    client
        .result(Request::new(
            verbs::SESSION_STATUS,
            Some(session.to_owned()),
            Value::Null,
        ))
        .expect("session status")
}

pub fn daemon_status(client: &Client) -> Value {
    client
        .result(Request::bare(verbs::DAEMON_STATUS))
        .expect("daemon status")
}

pub fn snapshot_line<'a>(snapshot: &'a str, role: &str, name: &str) -> &'a str {
    let needle = format!("- {role} \"{name}\"");
    snapshot
        .lines()
        .find(|line| line.contains(&needle))
        .unwrap_or_else(|| panic!("missing {needle} in:\n{snapshot}"))
}

pub fn ref_of(line: &str) -> String {
    let start = line.find("[ref=").expect("ref attribute") + 5;
    let rest = &line[start..];
    let end = rest.find(']').expect("ref end");
    rest[..end].to_owned()
}

pub fn box_of(line: &str) -> (f32, f32, f32, f32) {
    let start = line.find("[box=").expect("box attribute") + 5;
    let rest = &line[start..];
    let end = rest.find(']').expect("box end");
    let (position, size) = rest[..end].split_once(' ').expect("box parts");
    let (x, y) = position.split_once(',').expect("box position");
    let (width, height) = size.split_once('x').expect("box size");
    (
        x.parse().unwrap(),
        y.parse().unwrap(),
        width.parse().unwrap(),
        height.parse().unwrap(),
    )
}
