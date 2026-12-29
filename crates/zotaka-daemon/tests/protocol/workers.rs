use std::thread;
use std::time::Duration;

use serde_json::Value;
use zotaka_protocol::{ActResult, verbs};

use crate::support::{
    FixtureServer, close_session, daemon_status, error_of, navigate, open, page_open,
    process_alive, session_status, start_daemon, start_daemon_with_args, status_field,
};

#[test]
fn two_sessions_run_in_two_workers_with_three_threads_and_separate_cookie_jars() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let first = open(&daemon, &server.url("/set-cookie"));
    let second = open(&daemon, &server.url("/fixture.html"));
    assert_ne!(first.session, second.session);
    let first_status = session_status(&daemon, &first.session);
    let second_status = session_status(&daemon, &second.session);
    let first_pid = first_status["worker_pid"]
        .as_i64()
        .expect("first worker pid") as i32;
    let second_pid = second_status["worker_pid"]
        .as_i64()
        .expect("second worker pid") as i32;
    assert_ne!(first_pid, second_pid);
    for (pid, status) in [(first_pid, &first_status), (second_pid, &second_status)] {
        assert_eq!(status["proc"]["threads"], 3);
        assert_eq!(status["proc"]["seccomp_mode"], 2);
        assert_eq!(status["proc"]["no_new_privs"], 1);
        assert_eq!(status["worker"]["threads"], 3);
        assert_eq!(status["worker"]["isolate_slots"], 1);
        assert_eq!(
            std::fs::read_dir(format!("/proc/{pid}/task"))
                .expect("task dir")
                .count(),
            3
        );
        assert_eq!(status_field(pid, "Seccomp").as_deref(), Some("2"));
        assert_eq!(status_field(pid, "NoNewPrivs").as_deref(), Some("1"));
    }
    let posture = &daemon_status(&daemon)["posture"];
    if posture["namespaces"].as_bool() == Some(true) {
        let daemon_pid = daemon.pid();
        for pid in [first_pid, second_pid] {
            let status = session_status(
                &daemon,
                if pid == first_pid {
                    &first.session
                } else {
                    &second.session
                },
            );
            assert_eq!(status["proc"]["same_pid_ns_as_daemon"], false);
            assert_eq!(status["proc"]["same_net_ns_as_daemon"], false);
            assert_eq!(status["proc"]["same_user_ns_as_daemon"], false);
            let nspid = status["proc"]["nspid"].as_array().expect("nspid");
            assert_eq!(nspid.last().and_then(Value::as_i64), Some(1));
            assert_ne!(
                status["proc"]["pid_ns"],
                Value::from(crate::support::namespace_inode(daemon_pid, "pid").unwrap_or(0))
            );
        }
        assert_ne!(
            first_status["proc"]["pid_ns"],
            second_status["proc"]["pid_ns"]
        );
        assert_ne!(
            first_status["proc"]["net_ns"],
            second_status["proc"]["net_ns"]
        );
    } else {
        eprintln!("user namespaces unavailable; namespace assertions skipped");
    }
    assert_eq!(first_status["cookies"]["sid"], "alpha");
    assert_eq!(second_status["cookies"].as_object().unwrap().len(), 0);
    let first_echo: ActResult =
        navigate(&daemon, Some(&first.session), &server.url("/echo-cookie"))
            .into_result()
            .expect("first echo");
    assert!(first_echo.title.contains("sid=alpha"));
    let second_echo: ActResult =
        navigate(&daemon, Some(&second.session), &server.url("/echo-cookie"))
            .into_result()
            .expect("second echo");
    assert_eq!(second_echo.title, "Cookie none");
    assert_eq!(
        session_status(&daemon, &first.session)["cookies"]["sid"],
        "alpha"
    );
    assert!(
        session_status(&daemon, &second.session)["cookies"]
            .as_object()
            .unwrap()
            .is_empty()
    );
    for (session, pid) in [(&first.session, first_pid), (&second.session, second_pid)] {
        let cgroup = session_status(&daemon, session)["cgroup"]
            .as_str()
            .map(str::to_owned);
        let closed = close_session(&daemon, session);
        assert!(closed.ok, "close failed: {closed:?}");
        assert!(crate::support::wait_until(Duration::from_secs(2), || {
            !process_alive(pid)
        }));
        if let Some(path) = cgroup {
            assert!(crate::support::wait_until(Duration::from_secs(1), || {
                !std::path::Path::new(&path).exists()
            }));
        }
    }
}

#[test]
fn warm_spare_absorbs_new_session_and_warm_cold_are_reported_separately() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let before = daemon_status(&daemon);
    assert_eq!(before["pool"]["target"], 1);
    assert_eq!(before["pool"]["warm_spares"], 1);
    let spare_pid = before["pool"]["pids"][0].as_i64().expect("spare pid") as i32;
    assert!(process_alive(spare_pid));
    let opened = open(&daemon, &server.url("/fixture.html"));
    let status = session_status(&daemon, &opened.session);
    assert_eq!(status["start"], "warm");
    assert_eq!(status["worker_pid"], spare_pid);
    let after = daemon_status(&daemon);
    assert_eq!(after["metrics"]["warm_starts"], 1);
    assert_eq!(after["metrics"]["cold_starts"], 0);
    assert!(after["metrics"]["warm_start_ms"].is_number());
    assert_eq!(after["sessions"][0]["worker_pid"], spare_pid);
    assert_eq!(after["sessions"][0]["session"], opened.session);
    assert_eq!(after["sessions"][0]["url"], server.url("/fixture.html"));
    assert_eq!(after["sessions"][0]["title"], "Zotaka Fixture");
    assert_eq!(after["sessions"][0]["generation"], 1);
    assert_eq!(after["sessions"][0]["revision"], opened.revision);
    assert!(after["sessions"][0]["revision"].as_u64().unwrap() >= 1);
    assert!(
        crate::support::wait_until(Duration::from_secs(3), || {
            let status = daemon_status(&daemon);
            status["pool"]["warm_spares"] == 1
                && status["pool"]["pids"][0].as_i64() != Some(spare_pid as i64)
        }),
        "warm spare was not replenished"
    );
    close_session(&daemon, &opened.session);

    let (_cold_dir, cold_daemon) = start_daemon_with_args(&["--warm-spares", "0"]);
    let cold_before = daemon_status(&cold_daemon);
    assert_eq!(cold_before["pool"]["warm_spares"], 0);
    let cold_opened = open(&cold_daemon, &server.url("/fixture.html"));
    let cold_status = session_status(&cold_daemon, &cold_opened.session);
    assert_eq!(cold_status["start"], "cold");
    assert!(cold_status["worker_pid"].is_number());
    let cold_after = daemon_status(&cold_daemon);
    assert_eq!(cold_after["metrics"]["warm_starts"], 0);
    assert_eq!(cold_after["metrics"]["cold_starts"], 1);
    assert!(cold_after["metrics"]["cold_start_ms"].is_number());
    assert_eq!(
        cold_after["posture"]["namespaces"],
        before["posture"]["namespaces"]
    );
    assert_eq!(
        daemon_status(&daemon)["posture"]["seccomp"].as_bool(),
        Some(true)
    );
}

#[test]
fn page_open_respects_tab_limit() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon_with_args(&["--max-tabs", "1"]);
    let opened = open(&daemon, &server.url("/fixture.html"));
    assert_eq!(opened.session, "s1");
    let status = session_status(&daemon, &opened.session);
    assert_eq!(status["tabs"], 1);
    assert_eq!(status["max_tabs"], 1);
    let rejected = page_open(&daemon, &opened.session);
    let error = error_of(rejected);
    assert_eq!(error.code, zotaka_protocol::ErrorCode::QuotaExceeded);
    assert!(error.retryable);
    assert_eq!(error.retry_after, Some(1));
    assert_eq!(error.session.as_deref(), Some(opened.session.as_str()));
    let snapshot = daemon.request(&zotaka_protocol::Request::new(
        verbs::SNAPSHOT,
        Some(opened.session.clone()),
        Value::Null,
    ));
    assert!(snapshot.ok);

    let (_dir2, roomy) = start_daemon_with_args(&["--max-tabs", "2"]);
    let opened = open(&roomy, &server.url("/fixture.html"));
    let second = page_open(&roomy, &opened.session);
    assert!(second.ok);
    let value = second.result.expect("page open result");
    assert_eq!(value["tabs"], 2);
    assert_eq!(value["page"], 1);
    let rejected = error_of(page_open(&roomy, &opened.session));
    assert_eq!(rejected.code, zotaka_protocol::ErrorCode::QuotaExceeded);
    assert_eq!(rejected.retry_after, Some(1));
    thread::sleep(Duration::from_millis(10));
}
