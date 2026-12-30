use std::env;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use zotaka_protocol::{ErrorCode, ProtocolError};

const START_TIMEOUT: Duration = Duration::from_secs(5);

pub fn ensure_daemon(socket_path: &Path) -> Result<(), ProtocolError> {
    ensure_daemon_with(socket_path, &daemon_binary())
}

pub fn ensure_daemon_with(socket_path: &Path, binary: &Path) -> Result<(), ProtocolError> {
    if UnixStream::connect(socket_path).is_ok() {
        return Ok(());
    }
    let mut command = Command::new(binary);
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
    let deadline = Instant::now() + START_TIMEOUT;
    loop {
        if UnixStream::connect(socket_path).is_ok() {
            let _ = std::thread::Builder::new()
                .name("zotaka-daemon-reaper".to_owned())
                .spawn(move || {
                    let _ = child.wait();
                });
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
