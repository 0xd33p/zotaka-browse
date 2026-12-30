#![allow(dead_code)]

pub mod mcp;

use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
use tempfile::TempDir;

#[path = "../../../zotaka-daemon/tests/shared/fixture_server.rs"]
mod server;

pub use server::FixtureServer;

pub fn binary(name: &str) -> PathBuf {
    let mcp = PathBuf::from(env!("CARGO_BIN_EXE_zotaka-mcp"));
    let directory = mcp.parent().expect("binary directory");
    let path = directory.join(name);
    assert!(
        path.is_file(),
        "{name} not found at {}; run cargo test --all-features from the workspace root",
        path.display()
    );
    path
}

pub struct DaemonGuard {
    socket_path: PathBuf,
    child: Option<Child>,
    _dir: TempDir,
}

impl DaemonGuard {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let socket_path = dir.path().join("zotakad.sock");
        let child = spawn_daemon(&socket_path);
        Self {
            socket_path,
            child: Some(child),
            _dir: dir,
        }
    }

    pub fn empty() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let socket_path = dir.path().join("zotakad.sock");
        Self {
            socket_path,
            child: None,
            _dir: dir,
        }
    }

    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    pub fn socket_arg(&self) -> String {
        self.socket_path.to_string_lossy().into_owned()
    }
}

fn spawn_daemon(socket_path: &Path) -> Child {
    let mut child = Command::new(binary("zotakad"))
        .arg("--socket")
        .arg(socket_path)
        .env_remove("ZOTAKA_WORKER_BIN")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn zotakad");
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if UnixStream::connect(socket_path).is_ok() {
            return child;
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

impl Drop for DaemonGuard {
    fn drop(&mut self) {
        if self.socket_path.exists() {
            let _ = run_cli(&["daemon", "stop", "--socket", &self.socket_arg()]);
        }
        if let Some(mut child) = self.child.take() {
            let deadline = Instant::now() + Duration::from_secs(3);
            loop {
                if child.try_wait().ok().flatten().is_some() {
                    break;
                }
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

pub fn run_cli(args: &[&str]) -> Output {
    Command::new(binary("zotaka"))
        .args(args)
        .env_remove("ZOTAKA_SOCKET")
        .env_remove("ZOTAKA_DAEMON_BIN")
        .output()
        .expect("run zotaka")
}

pub fn run_mcp_binary(args: &[&str], envs: &[(&str, &str)]) -> Output {
    let mut command = Command::new(binary("zotaka-mcp"));
    command
        .args(args)
        .env_remove("ZOTAKA_SOCKET")
        .env_remove("ZOTAKA_MCP_TOOLS");
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("run zotaka-mcp")
}

pub fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

pub fn open_json(socket: &str, url: &str) -> Value {
    let opened = run_cli(&["open", url, "--json", "--socket", socket]);
    assert!(opened.status.success(), "stderr: {}", stderr_of(&opened));
    serde_json::from_str(&stdout_of(&opened)).expect("open json")
}

pub fn cli_json(args: &[&str]) -> Value {
    let output = run_cli(args);
    assert!(
        output.status.success(),
        "stdout: {} stderr: {}",
        stdout_of(&output),
        stderr_of(&output)
    );
    serde_json::from_str(&stdout_of(&output)).expect("cli json")
}

pub fn cli_error_json(args: &[&str]) -> Value {
    let output = run_cli(args);
    assert!(
        !output.status.success(),
        "expected failure, stdout: {}",
        stdout_of(&output)
    );
    assert_eq!(output.status.code(), Some(1));
    serde_json::from_str(&stdout_of(&output)).expect("cli error json")
}

pub fn find_ref(snapshot: &str, role: &str, name: &str) -> String {
    for line in snapshot.lines() {
        let role_match =
            line.contains(&format!("- {role} ")) || line.contains(&format!("- {role} ["));
        if !role_match || !line.contains(name) {
            continue;
        }
        if let Some(start) = line.find("[ref=") {
            let rest = &line[start + 5..];
            if let Some(end) = rest.find(']') {
                return rest[..end].to_owned();
            }
        }
    }
    panic!("missing ref for {role} {name} in:\n{snapshot}");
}
