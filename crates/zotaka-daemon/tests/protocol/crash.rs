use std::fs;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;
use zotaka_protocol::{ActResult, ErrorCode, Request, SnapshotResult, verbs};

use crate::support::{
    FixtureServer, child_pids, close_session, daemon_status, error_of, kill_signal, navigate, open,
    process_alive, session_status, snapshot, snapshot_request, start_daemon,
    start_daemon_with_args, wait_until,
};

#[test]
fn kill_9_worker_yields_typed_retryable_error_and_retry_succeeds() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/fixture.html"));
    let before = session_status(&daemon, &opened.session);
    let old_pid = before["worker_pid"].as_i64().expect("worker pid") as i32;
    let old_cgroup = before["cgroup"].as_str().map(str::to_owned);
    assert_eq!(snapshot(&daemon, &opened.session).generation, 1);
    kill_signal(old_pid, "9");
    assert!(wait_until(Duration::from_secs(2), || !process_alive(
        old_pid
    )));
    let failure = daemon.request(&snapshot_request(&opened.session));
    let error = error_of(failure);
    assert_eq!(error.code, ErrorCode::WorkerCrashed);
    assert!(error.retryable);
    assert_eq!(error.session.as_deref(), Some(opened.session.as_str()));
    assert_eq!(error.generation, 1);
    assert!(error.message.contains("worker crashed"));
    if let Some(path) = &old_cgroup {
        assert!(wait_until(Duration::from_secs(1), || !Path::new(path).exists()));
    }
    let after_crash = daemon_status(&daemon);
    assert!(after_crash["posture"].is_object());
    assert_eq!(after_crash["metrics"]["worker_crashes"], 1);
    assert_eq!(after_crash["sessions"][0]["worker_pid"], Value::Null);

    let retry: SnapshotResult = daemon
        .request(&snapshot_request(&opened.session))
        .into_result()
        .expect("retry snapshot");
    assert_eq!(retry.session, opened.session);
    assert_eq!(retry.generation, 0);
    let recovered = session_status(&daemon, &opened.session);
    let new_pid = recovered["worker_pid"].as_i64().expect("new pid") as i32;
    assert_ne!(new_pid, old_pid);
    assert!(process_alive(new_pid));
    assert_eq!(recovered["proc"]["threads"], 1);
    assert_eq!(recovered["proc"]["seccomp_mode"], 2);
    assert_eq!(recovered["cookies"], Value::Object(Default::default()));
    let retried: ActResult = navigate(&daemon, Some(&opened.session), &server.url("/fixture.html"))
        .into_result()
        .expect("retry navigate");
    assert_eq!(retried.generation, 1);
    assert_eq!(retried.title, "Zotaka Fixture");
    assert_eq!(snapshot(&daemon, &opened.session).title, "Zotaka Fixture");
    assert!(close_session(&daemon, &opened.session).ok);
    assert!(wait_until(Duration::from_secs(2), || !process_alive(
        new_pid
    )));
}

#[test]
fn cgroup_oom_yields_typed_error_with_retry_and_no_leak() {
    let server = FixtureServer::start();
    let (_dir, daemon) =
        start_daemon_with_args(&["--memory-max-bytes", "33554432", "--warm-spares", "0"]);
    let status = daemon_status(&daemon);
    if status["posture"]["cgroup"].as_bool() != Some(true) {
        eprintln!("cgroup v2 delegation unavailable; memory.max assertions skipped");
        return;
    }
    assert_eq!(status["quotas"]["memory_max_bytes"], 33554432);
    let opened = open(&daemon, &server.url("/fixture.html"));
    let before = session_status(&daemon, &opened.session);
    let old_pid = before["worker_pid"].as_i64().expect("worker pid") as i32;
    let old_cgroup = before["cgroup"].as_str().expect("cgroup path").to_owned();
    assert_eq!(
        fs::read_to_string(Path::new(&old_cgroup).join("memory.max")).expect("memory.max"),
        "33554432\n"
    );
    assert_eq!(
        fs::read_to_string(Path::new(&old_cgroup).join("memory.swap.max"))
            .expect("memory.swap.max"),
        "0\n"
    );
    assert_eq!(
        fs::read_to_string(Path::new(&old_cgroup).join("pids.max")).expect("pids.max"),
        "1\n"
    );
    let failure = navigate(&daemon, Some(&opened.session), &server.url("/huge"));
    let error = error_of(failure);
    assert_eq!(error.code, ErrorCode::WorkerCrashed);
    assert!(error.retryable);
    assert_eq!(error.session.as_deref(), Some(opened.session.as_str()));
    assert!(
        error.message.contains("out of memory"),
        "message: {}",
        error.message
    );
    assert_eq!(error.retry_after, Some(1));
    assert!(wait_until(Duration::from_secs(2), || !process_alive(
        old_pid
    )));
    assert!(wait_until(Duration::from_secs(1), || !Path::new(
        &old_cgroup
    )
    .exists()));
    assert!(daemon_status(&daemon)["posture"].is_object());
    assert_eq!(daemon_status(&daemon)["metrics"]["worker_crashes"], 1);

    let retry = snapshot(&daemon, &opened.session);
    assert_eq!(retry.generation, 0);
    let recovered = session_status(&daemon, &opened.session);
    let new_pid = recovered["worker_pid"].as_i64().expect("new pid") as i32;
    assert_ne!(new_pid, old_pid);
    let new_cgroup = recovered["cgroup"].as_str().expect("new cgroup").to_owned();
    assert_ne!(new_cgroup, old_cgroup);
    let retried = navigate(&daemon, Some(&opened.session), &server.url("/fixture.html"))
        .into_result::<ActResult>()
        .expect("retry navigate");
    assert_eq!(retried.generation, 1);
    assert!(close_session(&daemon, &opened.session).ok);
    assert!(wait_until(Duration::from_secs(2), || {
        !process_alive(new_pid) && !Path::new(&new_cgroup).exists()
    }));
    assert!(
        wait_until(Duration::from_secs(2), || {
            child_pids(daemon.pid()).is_empty()
        }),
        "leaked workers: {:?}",
        child_pids(daemon.pid())
    );
}

#[test]
fn idle_session_is_saved_then_reaped() {
    let server = FixtureServer::start();
    let (_dir, daemon, state_dir) = crate::support::start_daemon_with_state(&[
        "--idle-timeout-ms",
        "150",
        "--warm-spares",
        "0",
    ]);
    let opened = open(&daemon, &server.url("/set-cookie"));
    let status = session_status(&daemon, &opened.session);
    let pid = status["worker_pid"].as_i64().expect("worker pid") as i32;
    let cgroup = status["cgroup"].as_str().map(str::to_owned);
    assert_eq!(status["cookies"]["sid"], "alpha");
    assert!(wait_until(Duration::from_secs(4), || {
        let reply = daemon.request(&Request::new(
            verbs::SESSION_STATUS,
            Some(opened.session.clone()),
            Value::Null,
        ));
        matches!(
            reply.error.as_ref().map(|error| error.code),
            Some(ErrorCode::NotFound)
        )
    }));
    let gone = daemon.request(&snapshot_request(&opened.session));
    assert_eq!(error_of(gone).code, ErrorCode::NotFound);
    let saved_path = state_dir.join(format!("{}.json", opened.session));
    assert!(
        saved_path.is_file(),
        "saved state missing at {}",
        saved_path.display()
    );
    let saved: Value =
        serde_json::from_str(&fs::read_to_string(&saved_path).expect("read saved state"))
            .expect("saved state json");
    assert_eq!(saved["session"], opened.session);
    assert_eq!(saved["cookies"]["sid"], "alpha");
    assert!(saved["saved_at"].is_u64());
    assert!(wait_until(Duration::from_secs(2), || {
        !process_alive(pid)
    }));
    if let Some(path) = cgroup {
        assert!(wait_until(Duration::from_secs(1), || {
            !Path::new(&path).exists()
        }));
    }
    let status = daemon_status(&daemon);
    assert_eq!(status["sessions"].as_array().unwrap().len(), 0);
    assert_eq!(status["metrics"]["sessions_reaped"], 1);
    let closed = daemon.request(&Request::new(
        verbs::SESSION_CLOSE,
        Some(opened.session.clone()),
        Value::Null,
    ));
    assert_eq!(error_of(closed).code, ErrorCode::NotFound);
}
