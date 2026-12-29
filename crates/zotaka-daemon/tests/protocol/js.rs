use std::time::{Duration, Instant};

use serde_json::Value;
use zotaka_protocol::{PageErrorKind, Request, verbs};

use crate::support::{
    FixtureServer, daemon_status, navigate, open, process_alive, session_status, snapshot,
    snapshot_request, start_daemon, start_daemon_with_args,
};

#[test]
fn script_rewrites_body_and_title_in_snapshot() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/js-rewrite.html"));
    assert_eq!(act.title, "After Script");
    assert_eq!(act.generation, 1);
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    let result = snapshot(&daemon, &act.session);
    assert_eq!(result.title, "After Script");
    let text = &result.snapshot;
    assert!(text.contains("title: After Script"));
    assert!(text.contains("- heading \"Rewritten body\""));
    assert!(text.contains("- paragraph \"Script ran\""));
    assert!(text.contains("- paragraph \"Appended by script\""));
    assert!(!text.contains("Replaced"));
    assert!(result.page_errors.is_empty());
}

#[test]
fn timers_promises_and_microtasks_run_in_order() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/js-order.html"));
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    let result = snapshot(&daemon, &act.session);
    assert!(
        result
            .snapshot
            .contains("- paragraph \"sync,promise,microtask,timeout\""),
        "snapshot:\n{}",
        result.snapshot
    );
    let messages: Vec<&str> = result
        .console
        .iter()
        .map(|entry| entry.message.as_str())
        .collect();
    assert_eq!(messages, vec!["sync-log"]);
    assert!(result.page_errors.is_empty());
}

#[test]
fn script_errors_are_typed_page_errors_in_act_and_snapshot() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/js-error.html"));
    assert_eq!(act.page_errors.len(), 2, "{:?}", act.page_errors);
    assert_eq!(act.page_errors[0].kind, PageErrorKind::Exception);
    assert!(
        act.page_errors[0].message.contains("broken widget"),
        "{:?}",
        act.page_errors[0]
    );
    assert_eq!(
        act.page_errors[0].source.as_deref(),
        Some(server.url("/js-error.html#script-0").as_str())
    );
    assert!(act.page_errors[0].line.is_some());
    assert_eq!(act.page_errors[1].kind, PageErrorKind::SyntaxError);

    let result = snapshot(&daemon, &act.session);
    assert!(result.snapshot.contains("- heading \"Still here\""));
    assert_eq!(result.page_errors, act.page_errors);

    let raw: Value = daemon
        .request(&snapshot_request(&act.session))
        .into_result()
        .expect("raw snapshot json");
    let errors = raw["pageErrors"].as_array().expect("pageErrors array");
    assert_eq!(errors.len(), 2);
    assert_eq!(errors[0]["kind"], "exception");
    assert!(
        errors[0]["message"]
            .as_str()
            .unwrap()
            .contains("broken widget")
    );
    assert!(
        errors[0]["source"]
            .as_str()
            .unwrap()
            .ends_with("/js-error.html#script-0")
    );
    assert!(errors[0]["line"].as_u64().unwrap() >= 1);
    assert!(errors[0]["column"].as_u64().unwrap() >= 1);
    assert_eq!(errors[1]["kind"], "syntax_error");
}

#[test]
fn external_script_is_fetched_through_daemon_and_executes() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/js-external.html"));
    assert_eq!(act.title, "External Script Loaded");
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    let result = snapshot(&daemon, &act.session);
    assert_eq!(result.title, "External Script Loaded");
    assert!(
        result
            .snapshot
            .contains("- heading \"Heading from external script\"")
    );
    assert!(result.page_errors.is_empty());
}

#[test]
fn busy_loop_is_stopped_by_watchdog_and_page_stays_usable() {
    let server = FixtureServer::start();
    let (_dir, daemon) =
        start_daemon_with_args(&["--script-timeout-ms", "200", "--warm-spares", "0"]);
    let started = Instant::now();
    let act = open(&daemon, &server.url("/js-busy.html"));
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(2),
        "watchdog took too long: {elapsed:?}"
    );
    assert_eq!(act.title, "Busy Fixture");
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    assert_eq!(act.page_errors[0].kind, PageErrorKind::Timeout);
    assert!(
        act.page_errors[0].message.contains("200 ms"),
        "{:?}",
        act.page_errors[0]
    );
    let status = session_status(&daemon, &act.session);
    let pid = status["worker_pid"].as_i64().expect("worker pid") as i32;
    assert!(process_alive(pid));
    let result = snapshot(&daemon, &act.session);
    assert!(result.snapshot.contains("- heading \"Static survives\""));
    assert_eq!(result.page_errors, act.page_errors);
    assert_eq!(daemon_status(&daemon)["metrics"]["worker_crashes"], 0);

    let recovered = navigate(&daemon, Some(&act.session), &server.url("/js-rewrite.html"))
        .into_result::<zotaka_protocol::ActResult>()
        .expect("navigate after watchdog");
    assert_eq!(recovered.title, "After Script");
    assert!(recovered.page_errors.is_empty());
    let after = session_status(&daemon, &act.session);
    assert_eq!(after["worker_pid"], pid);
    assert!(process_alive(pid));
    assert!(
        snapshot(&daemon, &act.session)
            .snapshot
            .contains("- heading \"Rewritten body\"")
    );
    assert_eq!(daemon_status(&daemon)["metrics"]["worker_crashes"], 0);
}

#[test]
fn heap_cap_exhaustion_returns_typed_error_and_worker_stays_alive() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon_with_args(&[
        "--js-heap-max-bytes",
        "16777216",
        "--script-timeout-ms",
        "5000",
        "--warm-spares",
        "0",
    ]);
    let started = Instant::now();
    let act = open(&daemon, &server.url("/js-heap.html"));
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "heap cap took too long"
    );
    assert_eq!(act.title, "Heap Fixture");
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    assert_eq!(act.page_errors[0].kind, PageErrorKind::HeapLimit);
    assert!(
        act.page_errors[0].message.contains("heap limit"),
        "{:?}",
        act.page_errors[0]
    );
    let status = session_status(&daemon, &act.session);
    let pid = status["worker_pid"].as_i64().expect("worker pid") as i32;
    assert!(status["page_create_ms"].as_f64().unwrap_or(0.0) > 0.0);
    assert_eq!(status["worker"]["threads"], 3);
    assert!(process_alive(pid));
    assert_eq!(daemon_status(&daemon)["metrics"]["worker_crashes"], 0);
    if let Some(cgroup) = status["cgroup"].as_str() {
        let events = std::fs::read_to_string(format!("{cgroup}/memory.events")).unwrap_or_default();
        let oom_kills = events
            .lines()
            .find_map(|line| line.strip_prefix("oom_kill "))
            .and_then(|value| value.trim().parse::<u64>().ok())
            .unwrap_or(0);
        assert_eq!(oom_kills, 0, "worker cgroup saw OOM kills");
    }
    let result = snapshot(&daemon, &act.session);
    assert!(result.snapshot.contains("- heading \"Heap page survives\""));
    assert_eq!(result.page_errors, act.page_errors);

    let raw = daemon.request(&Request::new(
        verbs::ACT,
        Some(act.session.clone()),
        serde_json::json!({ "ops": [ { "op": "navigate", "args": { "url": server.url("/js-rewrite.html") } } ] }),
    ));
    let value: zotaka_protocol::ActResult = raw.into_result().expect("navigate after heap cap");
    assert_eq!(value.title, "After Script");
    assert!(value.page_errors.is_empty());
    let after = session_status(&daemon, &act.session);
    assert_eq!(after["worker_pid"], pid);
    assert!(process_alive(pid));
    assert_eq!(daemon_status(&daemon)["metrics"]["worker_crashes"], 0);
}

#[test]
fn busy_loop_in_timer_microtask_is_stopped_by_watchdog() {
    let server = FixtureServer::start();
    let (_dir, daemon) =
        start_daemon_with_args(&["--script-timeout-ms", "150", "--warm-spares", "0"]);
    let started = Instant::now();
    let act = open(&daemon, &server.url("/js-timer-busy.html"));
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(2),
        "timer microtask watchdog took too long: {elapsed:?}"
    );
    assert_eq!(act.title, "Timer Busy Fixture");
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    assert_eq!(act.page_errors[0].kind, PageErrorKind::Timeout);
    let status = session_status(&daemon, &act.session);
    let pid = status["worker_pid"].as_i64().expect("worker pid") as i32;
    assert!(process_alive(pid));
    let result = snapshot(&daemon, &act.session);
    assert!(
        result
            .snapshot
            .contains("- heading \"Timer page survives\"")
    );
    assert_eq!(result.page_errors, act.page_errors);
    assert_eq!(daemon_status(&daemon)["metrics"]["worker_crashes"], 0);
}
