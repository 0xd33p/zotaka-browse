use serde_json::Value;

use crate::support::{DaemonGuard, FixtureServer, run_cli, stderr_of, stdout_of};

#[test]
fn open_failures_exit_nonzero_with_typed_json() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let cases = [
        (server.url("/fail"), "fetch_failed", true),
        (
            "ftp://127.0.0.1/fixture.html".to_owned(),
            "unsupported",
            false,
        ),
    ];
    for (url, expected_code, expected_retryable) in cases {
        let output = run_cli(&["open", &url, "--json", "--socket", &socket]);
        assert!(!output.status.success(), "expected failure for {url}");
        assert_eq!(output.status.code(), Some(1), "url: {url}");
        let value: Value = serde_json::from_str(&stdout_of(&output)).unwrap_or_else(|error| {
            panic!("invalid json for {url}: {error}: {}", stdout_of(&output))
        });
        assert_eq!(value["code"], expected_code, "url: {url}");
        assert!(
            value["message"]
                .as_str()
                .is_some_and(|message| !message.is_empty())
        );
        assert_eq!(value["retryable"], expected_retryable, "url: {url}");
        assert!(value.get("session").is_some());
        assert!(value.get("generation").is_some());
        assert!(stderr_of(&output).contains(expected_code));
    }
    let alive = run_cli(&[
        "open",
        &server.url("/fixture.html"),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(alive.status.success(), "stderr: {}", stderr_of(&alive));
    let value: Value = serde_json::from_str(&stdout_of(&alive)).expect("json");
    assert_eq!(value["title"], "Zotaka Fixture");

    let legacy = run_cli(&[
        "open",
        &server.url("/invalid-utf8"),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(legacy.status.success(), "stderr: {}", stderr_of(&legacy));
    let value: Value = serde_json::from_str(&stdout_of(&legacy)).expect("json");
    assert_eq!(value["title"], "Bad \u{fffd} byte");
    assert!(
        value["snapshot"]
            .as_str()
            .is_some_and(|snapshot| snapshot.contains("bad \u{fffd} byte")),
        "{value}"
    );
}

#[test]
fn challenge_navigation_exits_nonzero_with_structured_json_and_keeps_page_inspectable() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let output = run_cli(&[
        "open",
        &server.url("/challenge/cloudflare"),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    let value: Value = serde_json::from_str(&stdout_of(&output)).expect("error json");
    assert_eq!(value["code"], "needs_human");
    assert_eq!(value["reason"], "challenge");
    assert_eq!(value["vendor"], "cloudflare");
    assert_eq!(value["retryable"], false);
    assert!(
        value["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    let session = value["session"].as_str().expect("session");
    assert_eq!(value["state"]["title"], "Just a moment...");
    assert!(stderr_of(&output).contains("needs_human"));

    assert!(!session.is_empty());
    let inspected = run_cli(&["snapshot", "--json", "--socket", &socket]);
    assert!(
        inspected.status.success(),
        "stderr: {}",
        stderr_of(&inspected)
    );
    let snapshot: Value = serde_json::from_str(&stdout_of(&inspected)).expect("snapshot json");
    assert_eq!(snapshot["title"], "Just a moment...");
    assert!(
        snapshot["snapshot"]
            .as_str()
            .is_some_and(|text| text.contains("Checking your browser")),
        "{snapshot}"
    );
}

#[test]
fn snapshot_without_session_returns_typed_error() {
    let guard = DaemonGuard::new();
    let output = run_cli(&["snapshot", "--json", "--socket", &guard.socket_arg()]);
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    let value: Value = serde_json::from_str(&stdout_of(&output)).expect("json");
    assert_eq!(value["code"], "not_found");
    assert_eq!(value["retryable"], false);
}

#[test]
fn cookies_and_storage_without_session_return_typed_error() {
    let guard = DaemonGuard::new();
    for command in ["cookies", "storage"] {
        let output = run_cli(&[command, "--json", "--socket", &guard.socket_arg()]);
        assert!(!output.status.success(), "{command} unexpectedly succeeded");
        assert_eq!(output.status.code(), Some(1));
        let value: Value = serde_json::from_str(&stdout_of(&output)).expect("json");
        assert_eq!(value["code"], "not_found");
        assert_eq!(value["retryable"], false);
        assert!(stderr_of(&output).contains("not_found"));
    }
}

#[test]
fn act_created_challenge_session_is_remembered_for_snapshot() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let ops = format!(
        r#"[{{"op":"navigate","args":{{"url":"{}"}}}}]"#,
        server.url("/challenge/datadome")
    );
    let output = run_cli(&["act", &ops, "--json", "--socket", &socket]);
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    let value: Value = serde_json::from_str(&stdout_of(&output)).expect("error json");
    assert_eq!(value["code"], "needs_human");
    assert_eq!(value["reason"], "challenge");
    assert_eq!(value["vendor"], "datadome");
    assert!(value["session"].as_str().is_some());

    let inspected = run_cli(&["snapshot", "--json", "--socket", &socket]);
    assert!(
        inspected.status.success(),
        "stderr: {}",
        stderr_of(&inspected)
    );
    let snapshot: Value = serde_json::from_str(&stdout_of(&inspected)).expect("snapshot json");
    assert_eq!(snapshot["title"], "DataDome Challenge");
    assert!(
        snapshot["snapshot"]
            .as_str()
            .is_some_and(|text| text.contains("Access check")),
        "{snapshot}"
    );
}
