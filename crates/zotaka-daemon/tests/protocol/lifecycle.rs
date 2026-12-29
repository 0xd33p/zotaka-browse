use std::fs;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::process::Command;

use serde_json::Value;
use tempfile::tempdir;
use zotaka_protocol::{Request, verbs};

use crate::support::DaemonProcess;

#[test]
fn daemon_stop_removes_socket_and_exits() {
    let dir = tempdir().expect("tempdir");
    let socket = dir.path().join("zotakad.sock");
    let mut daemon = DaemonProcess::start(&socket);
    assert!(socket.exists());
    let response = daemon.request(&Request::bare(verbs::DAEMON_STOP));
    assert!(response.ok);
    assert_eq!(
        response.result,
        Some(serde_json::json!({ "stopped": true }))
    );
    let status = daemon.wait_stop();
    assert!(status.success());
    assert!(!socket.exists());
}

#[test]
fn socket_directory_has_safe_permissions_and_runtime_layout() {
    let dir = tempdir().expect("tempdir");
    let daemon = DaemonProcess::start_in_runtime(dir.path());
    let socket = dir.path().join("zotaka").join("zotakad.sock");
    assert_eq!(daemon.socket_path(), socket);
    let directory_metadata =
        fs::metadata(socket.parent().expect("socket parent")).expect("dir meta");
    assert_eq!(directory_metadata.permissions().mode() & 0o777, 0o700);
    let socket_metadata = fs::metadata(&socket).expect("socket meta");
    assert!(socket_metadata.file_type().is_socket());
    assert_eq!(socket_metadata.permissions().mode() & 0o777, 0o600);
}

#[test]
fn env_socket_override_starts_daemon_at_custom_path() {
    let dir = tempdir().expect("tempdir");
    let socket = dir.path().join("custom.sock");
    let daemon = DaemonProcess::start_with_env_socket(&socket);
    assert!(socket.exists());
    let response = daemon.request(&Request::new("bogus", None, Value::Null));
    assert!(!response.ok);
}

#[test]
fn existing_regular_file_at_socket_path_is_not_removed() {
    let dir = tempdir().expect("tempdir");
    let socket = dir.path().join("not-a-socket");
    fs::write(&socket, "keep").expect("write regular file");
    let output = Command::new(env!("CARGO_BIN_EXE_zotakad"))
        .arg("--socket")
        .arg(&socket)
        .output()
        .expect("run zotakad");
    assert!(!output.status.success());
    assert_eq!(fs::read_to_string(&socket).expect("read file"), "keep");
}
