use std::time::{Duration, Instant};

use zotaka_protocol::PageErrorKind;

use crate::support::{
    FixtureServer, daemon_status, open, process_alive, session_status, snapshot, start_daemon,
    start_daemon_with_args,
};

#[test]
fn missing_module_script_is_a_typed_network_page_error() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/esm-missing.html"));
    assert_eq!(act.title, "Module Missing");
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    let error = &act.page_errors[0];
    assert_eq!(error.kind, PageErrorKind::Network);
    assert_eq!(
        error.source.as_deref(),
        Some(server.url("/missing-module.js").as_str())
    );
    assert!(error.message.contains("404"), "{error:?}");
    let result = snapshot(&daemon, &act.session);
    assert!(result.snapshot.contains("- heading \"Server\""));
    assert_eq!(result.page_errors, act.page_errors);
}

#[test]
fn missing_static_import_is_a_typed_network_page_error() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/esm-bad-import.html"));
    assert_eq!(act.title, "Bad Import");
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    let error = &act.page_errors[0];
    assert_eq!(error.kind, PageErrorKind::Network);
    assert_eq!(
        error.source.as_deref(),
        Some(server.url("/missing-dep.js").as_str())
    );
    assert!(error.message.contains("missing-dep.js"), "{error:?}");
    assert!(error.message.contains("404"), "{error:?}");
}

#[test]
fn unmapped_bare_specifier_is_a_typed_unsupported_page_error() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/esm-bare-missing.html"));
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    let error = &act.page_errors[0];
    assert_eq!(error.kind, PageErrorKind::Unsupported);
    assert!(error.message.contains("missing-package"), "{error:?}");
    assert!(
        error
            .source
            .as_deref()
            .is_some_and(|source| source.ends_with("#script-0")),
        "{error:?}"
    );
    assert!(error.line.is_some(), "{error:?}");
}

#[test]
fn module_syntax_errors_are_typed_and_do_not_stop_the_page() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/esm-syntax.html"));
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    let error = &act.page_errors[0];
    assert_eq!(error.kind, PageErrorKind::SyntaxError);
    assert_eq!(
        error.source.as_deref(),
        Some(server.url("/esm-syntax.js").as_str())
    );
    assert_eq!(error.line, Some(2));
    let result = snapshot(&daemon, &act.session);
    assert!(result.snapshot.contains("- heading \"Server\""));
}

#[test]
fn module_runtime_throws_are_typed_exceptions() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/esm-throw.html"));
    assert_eq!(act.title, "Before Throw");
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    let error = &act.page_errors[0];
    assert_eq!(error.kind, PageErrorKind::Exception);
    assert!(error.message.contains("module exploded"), "{error:?}");
    assert_eq!(
        error.source.as_deref(),
        Some(server.url("/esm-throw.js").as_str())
    );
    assert_eq!(error.line, Some(2));
}

#[test]
fn invalid_import_map_is_a_typed_syntax_error() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/esm-invalid-importmap.html"));
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    let error = &act.page_errors[0];
    assert_eq!(error.kind, PageErrorKind::SyntaxError);
    assert!(error.message.contains("import map"), "{error:?}");
    let result = snapshot(&daemon, &act.session);
    assert!(result.snapshot.contains("- heading \"Server\""));
}

#[test]
fn module_busy_loop_is_stopped_by_the_watchdog() {
    let server = FixtureServer::start();
    let (_dir, daemon) =
        start_daemon_with_args(&["--script-timeout-ms", "150", "--warm-spares", "0"]);
    let started = Instant::now();
    let act = open(&daemon, &server.url("/esm-busy.html"));
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "module watchdog took too long: {:?}",
        started.elapsed()
    );
    assert_eq!(act.title, "Module Busy");
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    assert_eq!(act.page_errors[0].kind, PageErrorKind::Timeout);
    let status = session_status(&daemon, &act.session);
    let pid = status["worker_pid"].as_i64().expect("worker pid") as i32;
    assert!(process_alive(pid));
    let result = snapshot(&daemon, &act.session);
    assert!(result.snapshot.contains("- heading \"Server\""));
    assert_eq!(daemon_status(&daemon)["metrics"]["worker_crashes"], 0);
}

#[test]
fn fetch_continuation_busy_loop_is_stopped_by_the_watchdog() {
    let server = FixtureServer::start();
    let (_dir, daemon) =
        start_daemon_with_args(&["--script-timeout-ms", "150", "--warm-spares", "0"]);
    let started = Instant::now();
    let act = open(&daemon, &server.url("/esm-promise-busy.html"));
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "promise watchdog took too long: {:?}",
        started.elapsed()
    );
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    assert_eq!(act.page_errors[0].kind, PageErrorKind::Timeout);
    let status = session_status(&daemon, &act.session);
    let pid = status["worker_pid"].as_i64().expect("worker pid") as i32;
    assert!(process_alive(pid));
    let result = snapshot(&daemon, &act.session);
    assert!(result.snapshot.contains("- heading \"Server\""));
    assert_eq!(daemon_status(&daemon)["metrics"]["worker_crashes"], 0);
}

#[test]
fn top_level_await_rejections_are_typed_page_errors() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/esm-tla-throw.html"));
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    let error = &act.page_errors[0];
    assert_eq!(error.kind, PageErrorKind::Exception);
    assert!(error.message.contains("tla exploded"), "{error:?}");
    let result = snapshot(&daemon, &act.session);
    assert!(result.snapshot.contains("- heading \"Server\""));
}

#[test]
fn failed_dynamic_import_is_a_typed_network_page_error() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/esm-dynamic-fail.html"));
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    let error = &act.page_errors[0];
    assert_eq!(error.kind, PageErrorKind::Network);
    assert_eq!(
        error.source.as_deref(),
        Some(server.url("/missing-dynamic.js").as_str())
    );
    assert!(error.message.contains("404"), "{error:?}");
    let result = snapshot(&daemon, &act.session);
    assert!(result.snapshot.contains("- heading \"Server\""));
}

#[test]
fn imported_module_syntax_error_is_a_typed_syntax_error() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/esm-bad-syntax.html"));
    assert_eq!(act.title, "Dep Syntax");
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    let error = &act.page_errors[0];
    assert_eq!(error.kind, PageErrorKind::SyntaxError);
    assert_eq!(
        error.source.as_deref(),
        Some(server.url("/esm-syntax.js").as_str())
    );
    assert_eq!(error.line, Some(2));
    let result = snapshot(&daemon, &act.session);
    assert!(result.snapshot.contains("- heading \"Server\""));
}
