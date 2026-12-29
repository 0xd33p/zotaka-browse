use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use tempfile::tempdir;
use zotaka_protocol::verbs;
use zotaka_protocol::worker_frame::write_frame;
use zotaka_protocol::{WorkerReady, WorkerResponse};

use crate::support::{
    DaemonProcess, FixtureServer, close_session, daemon_status, error_of, namespace_inode, open,
    process_alive, session_status, start_daemon, status_field, wait_until,
};

#[test]
fn sandbox_posture_is_visible_from_proc_and_worker_probes_are_denied() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let status = daemon_status(&daemon);
    let posture = &status["posture"];
    assert_eq!(posture["seccomp"].as_bool(), Some(true));
    assert!(posture["cgroup"].is_boolean());
    if posture["cgroup"] == true {
        assert!(posture["cgroup_root"].as_str().is_some());
    }
    let opened = open(&daemon, &server.url("/fixture.html"));
    let session = session_status(&daemon, &opened.session);
    let pid = session["worker_pid"].as_i64().expect("worker pid") as i32;
    let proc = &session["proc"];
    assert_eq!(proc["threads"], 3);
    assert_eq!(proc["ppid"], daemon.pid());
    assert_eq!(proc["seccomp_mode"], 2);
    assert_eq!(proc["no_new_privs"], 1);
    assert_eq!(session["worker"]["threads"], 3);
    assert_eq!(session["worker"]["js_snapshot_loaded"], true);
    assert!(session["worker"]["js_snapshot_bytes"].as_u64().unwrap_or(0) > 0);
    assert!(session["worker"]["page_create_us"].as_u64().unwrap_or(0) > 0);
    assert!(session["page_create_ms"].as_f64().unwrap_or(0.0) > 0.0);
    assert_eq!(session["worker"]["isolate_slots"], 1);
    assert_eq!(session["worker"]["seccomp_mode"], 2);
    assert_eq!(session["worker"]["fork_denied"].as_bool(), Some(true));
    assert_eq!(session["worker"]["socket_denied"].as_bool(), Some(true));
    assert_eq!(session["worker"]["exec_denied"].as_bool(), Some(true));
    assert_eq!(status_field(pid, "Seccomp").as_deref(), Some("2"));
    assert_eq!(status_field(pid, "NoNewPrivs").as_deref(), Some("1"));
    if session["worker"]["landlock_abi"].is_null() {
        eprintln!("landlock unavailable in this environment; filesystem denial not asserted");
    } else {
        assert_eq!(
            session["worker"]["landlock_open_denied"].as_bool(),
            Some(true)
        );
    }
    if posture["namespaces"].as_bool() == Some(true) {
        assert_eq!(proc["same_pid_ns_as_daemon"], false);
        assert_eq!(proc["same_net_ns_as_daemon"], false);
        assert_eq!(proc["same_user_ns_as_daemon"], false);
        let nspid = status_field(pid, "NSpid").expect("NSpid");
        assert_eq!(nspid.split_whitespace().last(), Some("1"));
        assert_eq!(
            status_field(pid, "PPid").as_deref(),
            Some(daemon.pid().to_string().as_str())
        );
        for namespace in ["pid", "net", "user"] {
            assert_ne!(
                namespace_inode(pid, namespace),
                namespace_inode(daemon.pid(), namespace),
                "{namespace} namespace matches daemon"
            );
        }
    } else {
        eprintln!("user namespaces unavailable; namespace assertions skipped");
    }
    assert!(close_session(&daemon, &opened.session).ok);
}

#[test]
fn daemon_reports_typed_error_when_worker_binary_cannot_start() {
    let server = FixtureServer::start();
    let dir = tempdir().expect("tempdir");
    let socket = dir.path().join("zotakad.sock");
    let daemon =
        DaemonProcess::start_with_config(&socket, &[], &[("ZOTAKA_WORKER_BIN", "/bin/false")]);
    let status = daemon_status(&daemon);
    assert!(status["posture"].is_object());
    let failure = daemon.request(&zotaka_protocol::Request::new(
        verbs::ACT,
        None,
        serde_json::json!({ "ops": [ { "op": "navigate", "args": { "url": server.url("/fixture.html") } } ] }),
    ));
    let error = error_of(failure);
    assert_eq!(error.code, zotaka_protocol::ErrorCode::WorkerCrashed);
    assert!(error.message.contains("failed to start worker"));
    assert!(daemon_status(&daemon)["posture"].is_object());
}

#[test]
fn daemon_returns_typed_error_on_malformed_worker_frame_mid_request() {
    let server = FixtureServer::start();
    let dir = tempdir().expect("tempdir");
    let mut ready_bytes = Vec::new();
    let ready = WorkerResponse::Ready(WorkerReady {
        protocol_version: zotaka_protocol::worker::WORKER_PROTOCOL_VERSION,
        threads: 3,
        isolate_slots: 1,
        landlock_abi: Some(8),
        landlock_open_denied: true,
        seccomp_mode: 2,
        fork_denied: true,
        socket_denied: true,
        exec_denied: true,
        js_snapshot_bytes: 452016,
        js_snapshot_loaded: true,
        page_create_us: 2300,
    });
    write_frame(&mut ready_bytes, &ready).expect("encode ready frame");
    let ready_path = dir.path().join("ready.bin");
    let bad_path = dir.path().join("bad.bin");
    fs::write(&ready_path, &ready_bytes).expect("write ready frame");
    fs::write(&bad_path, [0u8, 0, 0, 2, 255, 255]).expect("write bad frame");
    let script_path = dir.path().join("fake-worker");
    let script = format!(
        "#!/bin/sh\ncat '{}' >&3\ncat '{}' >&3\nsleep 3\n",
        ready_path.display(),
        bad_path.display()
    );
    fs::write(&script_path, script).expect("write script");
    fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755)).expect("chmod script");
    let socket = dir.path().join("zotakad.sock");
    let script_arg = script_path.to_string_lossy().into_owned();
    let daemon = DaemonProcess::start_with_config(
        &socket,
        &["--pids-max", "0"],
        &[("ZOTAKA_WORKER_BIN", script_arg.as_str())],
    );
    let before = daemon_status(&daemon);
    let spare_pid = before["pool"]["pids"][0].as_i64().expect("spare pid") as i32;
    let reply = daemon.request(&zotaka_protocol::Request::new(
        verbs::ACT,
        None,
        serde_json::json!({ "ops": [ { "op": "navigate", "args": { "url": server.url("/fixture.html") } } ] }),
    ));
    let error = error_of(reply);
    assert_eq!(error.code, zotaka_protocol::ErrorCode::WorkerCrashed);
    assert!(error.retryable);
    assert!(
        error.message.contains("worker protocol failure"),
        "message: {}",
        error.message
    );
    assert!(wait_until(Duration::from_secs(2), || {
        !process_alive(spare_pid)
    }));
    let status = daemon_status(&daemon);
    assert_eq!(status["metrics"]["worker_crashes"], 1);
    assert!(status["posture"].is_object());
}

#[test]
fn daemon_survives_malformed_worker_handshake_frames() {
    let server = FixtureServer::start();
    let dir = tempdir().expect("tempdir");
    let script_path = dir.path().join("bad-worker");
    fs::write(
        &script_path,
        "#!/bin/sh\nprintf 'this is not a worker frame' >&3\nsleep 1\n",
    )
    .expect("write script");
    fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755)).expect("chmod script");
    let socket = dir.path().join("zotakad.sock");
    let script = script_path.to_string_lossy().into_owned();
    let daemon =
        DaemonProcess::start_with_config(&socket, &[], &[("ZOTAKA_WORKER_BIN", script.as_str())]);
    let reply = daemon.request(&zotaka_protocol::Request::new(
        verbs::ACT,
        None,
        serde_json::json!({ "ops": [ { "op": "navigate", "args": { "url": server.url("/fixture.html") } } ] }),
    ));
    let error = error_of(reply);
    assert_eq!(error.code, zotaka_protocol::ErrorCode::WorkerCrashed);
    assert!(error.message.contains("failed to start worker"));
    let status = daemon_status(&daemon);
    assert!(status["metrics"]["last_spawn_error"].is_string());
    assert!(
        status["metrics"]["last_spawn_error"]
            .as_str()
            .is_some_and(|message| message.contains("frame"))
    );
}
