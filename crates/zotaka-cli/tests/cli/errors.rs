use serde_json::Value;

use crate::support::{DaemonGuard, FixtureServer, run_cli, stderr_of, stdout_of};

#[test]
fn open_failures_exit_nonzero_with_typed_json() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let cases = [
        (server.url("/fail"), "fetch_failed", true),
        (server.url("/invalid-utf8"), "parse_failed", false),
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
