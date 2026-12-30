use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
use tempfile::TempDir;
use zotaka_protocol::socket::{RUNTIME_DIR_NAME, SOCKET_FILE_NAME};

#[path = "../../shared/fixture_server.rs"]
mod server;

pub use server::FixtureServer;
mod client;
mod proc;
pub use client::*;
pub use proc::*;
use zotaka_protocol::{Request, Response, verbs};

pub struct DaemonProcess {
    child: Child,
    socket_path: PathBuf,
}

impl DaemonProcess {
    pub fn start(socket_path: &Path) -> Self {
        Self::start_with_config(socket_path, &[], &[])
    }

    pub fn start_with_args(socket_path: &Path, args: &[&str]) -> Self {
        Self::start_with_config(socket_path, args, &[])
    }

    pub fn start_with_state(socket_path: &Path, state_dir: &Path, args: &[&str]) -> Self {
        let state_arg = state_dir.to_string_lossy().into_owned();
        let mut full_args = args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
        full_args.push("--state-dir".to_owned());
        full_args.push(state_arg);
        let refs = full_args.iter().map(String::as_str).collect::<Vec<_>>();
        Self::start_with_args(socket_path, &refs)
    }

    pub fn start_with_config(socket_path: &Path, args: &[&str], env: &[(&str, &str)]) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_zotakad"));
        command
            .arg("--socket")
            .arg(socket_path)
            .args(args)
            .env_remove("ZOTAKA_WORKER_BIN")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        for (key, value) in env {
            command.env(key, value);
        }
        let child = command.spawn().expect("spawn zotakad");
        Self::wait_ready(child, socket_path.to_path_buf())
    }

    pub fn pid(&self) -> i32 {
        self.child.id() as i32
    }

    pub fn start_in_runtime(runtime_dir: &Path) -> Self {
        let child = Command::new(env!("CARGO_BIN_EXE_zotakad"))
            .env("XDG_RUNTIME_DIR", runtime_dir)
            .env_remove("ZOTAKA_SOCKET")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn zotakad");
        let socket_path = runtime_dir.join(RUNTIME_DIR_NAME).join(SOCKET_FILE_NAME);
        Self::wait_ready(child, socket_path)
    }

    pub fn start_with_env_socket(socket_path: &Path) -> Self {
        let child = Command::new(env!("CARGO_BIN_EXE_zotakad"))
            .env("ZOTAKA_SOCKET", socket_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn zotakad");
        Self::wait_ready(child, socket_path.to_path_buf())
    }

    fn wait_ready(mut child: Child, socket_path: PathBuf) -> Self {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if UnixStream::connect(&socket_path).is_ok() {
                return Self { child, socket_path };
            }
            if let Ok(Some(status)) = child.try_wait() {
                panic!("zotakad exited early with {status}");
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = child.kill();
        let _ = child.wait();
        panic!("zotakad did not become ready at {}", socket_path.display());
    }

    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    pub fn send_raw(&self, raw: &str) -> Value {
        let mut stream = UnixStream::connect(&self.socket_path).expect("connect daemon");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("set read timeout");
        stream.write_all(raw.as_bytes()).expect("write raw request");
        stream.flush().expect("flush raw request");
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).expect("read response line");
        serde_json::from_str(&line)
            .unwrap_or_else(|error| panic!("invalid reply {line:?}: {error}"))
    }

    pub fn request(&self, request: &Request) -> Response {
        let mut raw = serde_json::to_string(request).expect("encode request");
        raw.push('\n');
        let value = self.send_raw(&raw);
        serde_json::from_value(value).expect("response envelope")
    }

    pub fn wait_stop(&mut self) -> ExitStatus {
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if let Ok(Some(status)) = self.child.try_wait() {
                return status;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        self.child.wait().expect("wait zotakad")
    }
}

impl Drop for DaemonProcess {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_some() {
            return;
        }
        let _ = self.request(&Request::bare(verbs::DAEMON_STOP));
        let _ = self.wait_stop();
    }
}

pub fn start_daemon() -> (TempDir, DaemonProcess) {
    let dir = tempfile::tempdir().expect("tempdir");
    let socket_path = dir.path().join("zotakad.sock");
    let daemon = DaemonProcess::start(&socket_path);
    (dir, daemon)
}

pub fn start_daemon_with_args(args: &[&str]) -> (TempDir, DaemonProcess) {
    let dir = tempfile::tempdir().expect("tempdir");
    let socket_path = dir.path().join("zotakad.sock");
    let daemon = DaemonProcess::start_with_args(&socket_path, args);
    (dir, daemon)
}

pub fn start_daemon_with_state(args: &[&str]) -> (TempDir, DaemonProcess, PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let socket_path = dir.path().join("zotakad.sock");
    let state_dir = dir.path().join("state");
    let daemon = DaemonProcess::start_with_state(&socket_path, &state_dir, args);
    (dir, daemon, state_dir)
}
