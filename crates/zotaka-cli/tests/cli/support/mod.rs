use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

#[path = "../../../../zotaka-daemon/tests/shared/fixture_server.rs"]
mod server;

pub use server::FixtureServer;

pub struct DaemonGuard {
    socket_path: PathBuf,
    _dir: TempDir,
}

impl DaemonGuard {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let socket_path = dir.path().join("zotakad.sock");
        Self {
            socket_path,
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

impl Drop for DaemonGuard {
    fn drop(&mut self) {
        if self.socket_path.exists() {
            let socket = self.socket_arg();
            let _ = run_cli(&["daemon", "stop", "--socket", &socket]);
        }
    }
}

pub fn run_cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_zotaka"))
        .args(args)
        .env_remove("ZOTAKA_SOCKET")
        .env_remove("ZOTAKA_DAEMON_BIN")
        .output()
        .expect("run zotaka")
}

pub fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}
