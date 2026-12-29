use std::env;
use std::fs;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use zotaka_protocol::{ErrorCode, ProtocolError};

const LAST_SESSION_FILE: &str = "last-session";

pub fn ensure_daemon(socket_path: &Path) -> Result<(), ProtocolError> {
    if UnixStream::connect(socket_path).is_ok() {
        return Ok(());
    }
    let binary = daemon_binary();
    let mut command = Command::new(&binary);
    command
        .arg("--socket")
        .arg(socket_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = command.spawn().map_err(|error| {
        ProtocolError::new(
            ErrorCode::DaemonUnavailable,
            format!("failed to start daemon {}: {error}", binary.display()),
        )
        .retryable(true)
    })?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if UnixStream::connect(socket_path).is_ok() {
            return Ok(());
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(ProtocolError::new(
                ErrorCode::DaemonUnavailable,
                format!("daemon exited early with {status}"),
            )
            .retryable(true));
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(ProtocolError::new(
                ErrorCode::DaemonUnavailable,
                "daemon did not become ready in time",
            )
            .retryable(true));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub fn read_last_session(socket_path: &Path) -> Option<String> {
    let contents = fs::read_to_string(last_session_path(socket_path)).ok()?;
    let trimmed = contents.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

pub fn write_last_session(socket_path: &Path, session: &str) {
    let path = last_session_path(socket_path);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, format!("{session}\n"));
}

fn last_session_path(socket_path: &Path) -> PathBuf {
    socket_path
        .parent()
        .map(|parent| parent.join(LAST_SESSION_FILE))
        .unwrap_or_else(|| PathBuf::from(LAST_SESSION_FILE))
}

fn daemon_binary() -> PathBuf {
    if let Some(path) = env::var_os("ZOTAKA_DAEMON_BIN") {
        return PathBuf::from(path);
    }
    if let Ok(executable) = env::current_exe()
        && let Some(directory) = executable.parent()
    {
        let candidate = directory.join("zotakad");
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from("zotakad")
}
