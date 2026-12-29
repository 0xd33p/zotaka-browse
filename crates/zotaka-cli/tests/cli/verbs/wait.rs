use serde_json::Value;

use super::{assert_envelope, open_json};
use crate::support::{DaemonGuard, FixtureServer, run_cli, stderr_of, stdout_of};

#[test]
fn wait_cli_resolves_conditions_and_times_out_with_pending_requests() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let opened = open_json(&socket, &server.url("/wait.html"));
    let session = opened["session"].as_str().expect("session").to_owned();

    let waited = run_cli(&[
        "wait",
        "--selector",
        "#late",
        "--timeout-ms",
        "3000",
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(
        waited.status.success(),
        "stdout: {} stderr: {}",
        stdout_of(&waited),
        stderr_of(&waited)
    );
    let value: Value = serde_json::from_str(&stdout_of(&waited)).expect("wait json");
    assert_eq!(value["session"], session);
    assert_eq!(value["settled"], true);
    assert!(value["pendingRequests"].as_array().unwrap().is_empty());
    assert!(value["pageErrors"].as_array().unwrap().is_empty());
    assert!(value["revision"].as_u64().is_some());

    let human = run_cli(&["wait", "--network-quiet", "--json", "--socket", &socket]);
    assert!(human.status.success(), "stderr: {}", stderr_of(&human));
    let human_text = run_cli(&["wait", "--network-quiet", "--socket", &socket]);
    assert!(
        human_text.status.success(),
        "stderr: {}",
        stderr_of(&human_text)
    );
    assert!(stdout_of(&human_text).contains("settled: true"));

    let timeout_page = open_json(&socket, &server.url("/wait-network.html"));
    let timeout_session = timeout_page["session"]
        .as_str()
        .expect("session")
        .to_owned();
    let timed_out = run_cli(&[
        "wait",
        "--text",
        "Loaded true",
        "--timeout-ms",
        "500",
        "--json",
        "--session",
        &timeout_session,
        "--socket",
        &socket,
    ]);
    assert!(!timed_out.status.success());
    assert_eq!(timed_out.status.code(), Some(1));
    let error: Value = serde_json::from_str(&stdout_of(&timed_out)).expect("timeout json");
    assert_envelope(&error, "timeout");
    assert_eq!(error["retryable"], true);
    assert_eq!(error["session"], timeout_session);
    let pending = error["pendingRequests"]
        .as_array()
        .expect("pendingRequests");
    assert!(
        pending
            .iter()
            .any(|url| url.as_str().is_some_and(|url| url.ends_with("/very-slow"))),
        "{error}"
    );
    assert!(stderr_of(&timed_out).contains("timeout"));

    let recovered = run_cli(&[
        "wait",
        "--network-quiet",
        "--timeout-ms",
        "2000",
        "--json",
        "--session",
        &timeout_session,
        "--socket",
        &socket,
    ]);
    assert!(
        recovered.status.success(),
        "stdout: {} stderr: {}",
        stdout_of(&recovered),
        stderr_of(&recovered)
    );

    let missing_condition =
        run_cli(&["wait", "--json", "--session", &session, "--socket", &socket]);
    assert!(!missing_condition.status.success());
    let value: Value = serde_json::from_str(&stdout_of(&missing_condition)).expect("error json");
    assert_envelope(&value, "malformed_request");
}
