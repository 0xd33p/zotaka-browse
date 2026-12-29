use std::time::{Duration, Instant};

use serde_json::{Value, json};
use zotaka_protocol::{ErrorCode, WaitResult, verbs};

use super::{network, send, wait};
use crate::support::{
    FixtureServer, error_of, open, snapshot, start_daemon, start_daemon_with_args, wait_until,
};

fn wait_ok(daemon: &crate::support::DaemonProcess, session: &str, params: Value) -> WaitResult {
    wait(daemon, session, params)
        .into_result::<WaitResult>()
        .expect("wait result")
}

fn wait_error(
    daemon: &crate::support::DaemonProcess,
    session: &str,
    params: Value,
) -> zotaka_protocol::ProtocolError {
    error_of(wait(daemon, session, params))
}

#[test]
fn wait_resolves_selector_text_text_gone_and_state_after_timers() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();

    let opened = open(&daemon, &server.url("/wait.html"));
    let initial = snapshot(&daemon, &opened.session);
    assert!(
        !initial.snapshot.contains("Delayed target"),
        "{}",
        initial.snapshot
    );
    assert!(
        !initial.snapshot.contains("Ready now"),
        "{}",
        initial.snapshot
    );
    assert!(
        !initial.snapshot.contains("state ready"),
        "{}",
        initial.snapshot
    );
    assert!(initial.snapshot.contains("idle"), "{}", initial.snapshot);
    assert!(
        initial.snapshot.contains("Transient note"),
        "{}",
        initial.snapshot
    );

    let selector = wait_ok(
        &daemon,
        &opened.session,
        json!({ "condition": { "selector": "#late" }, "timeoutMs": 3000 }),
    );
    assert!(selector.settled);
    assert!(selector.pending_requests.is_empty());
    assert!(
        selector.page_errors.is_empty(),
        "{:?}",
        selector.page_errors
    );
    assert!(selector.revision >= opened.revision);
    assert!(
        snapshot(&daemon, &opened.session)
            .snapshot
            .contains("Delayed target")
    );

    let text_page = open(&daemon, &server.url("/wait.html"));
    assert!(
        !snapshot(&daemon, &text_page.session)
            .snapshot
            .contains("Ready now")
    );
    let text = wait_ok(
        &daemon,
        &text_page.session,
        json!({ "condition": { "text": "Ready now" }, "timeoutMs": 3000 }),
    );
    assert!(text.settled);
    assert!(
        snapshot(&daemon, &text_page.session)
            .snapshot
            .contains("Ready now")
    );

    let gone_page = open(&daemon, &server.url("/wait.html"));
    assert!(
        snapshot(&daemon, &gone_page.session)
            .snapshot
            .contains("Transient note")
    );
    let gone = wait_ok(
        &daemon,
        &gone_page.session,
        json!({ "condition": { "textGone": "Transient note" }, "timeoutMs": 3000 }),
    );
    assert!(gone.settled);
    assert!(
        !snapshot(&daemon, &gone_page.session)
            .snapshot
            .contains("Transient note")
    );

    let state_page = open(&daemon, &server.url("/wait.html"));
    assert!(
        !snapshot(&daemon, &state_page.session)
            .snapshot
            .contains("state ready")
    );
    let state = wait_ok(
        &daemon,
        &state_page.session,
        json!({ "condition": { "state": "window.__ready === true" }, "timeoutMs": 3000 }),
    );
    assert!(state.settled);
    assert!(
        snapshot(&daemon, &state_page.session)
            .snapshot
            .contains("state ready")
    );
}

#[test]
fn network_quiet_resolves_on_idle_page() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/fixture.html"));
    let quiet = wait_ok(
        &daemon,
        &opened.session,
        json!({ "condition": { "networkQuiet": true }, "timeoutMs": 2000 }),
    );
    assert!(quiet.settled);
    assert!(quiet.pending_requests.is_empty());
    assert_eq!(quiet.url, server.url("/fixture.html"));
}

#[test]
fn deferred_fetch_completes_during_wait_and_is_recorded() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/wait-network.html"));
    assert!(
        !snapshot(&daemon, &opened.session)
            .snapshot
            .contains("Loaded true")
    );
    let result = wait_ok(
        &daemon,
        &opened.session,
        json!({ "condition": { "text": "Loaded true" }, "timeoutMs": 4000 }),
    );
    assert!(result.settled);
    assert!(result.pending_requests.is_empty());
    assert!(
        snapshot(&daemon, &opened.session)
            .snapshot
            .contains("Loaded true")
    );
    let network_result: Value = network(&daemon, &opened.session)
        .into_result()
        .expect("network result");
    let requests = network_result["requests"].as_array().expect("requests");
    let very_slow = requests
        .iter()
        .find(|request| {
            request["url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/very-slow"))
        })
        .expect("very-slow request recorded");
    assert_eq!(very_slow["status"], 200);
    assert_eq!(very_slow["kind"], "fetch");
    assert!(
        very_slow["durationMs"].as_u64().unwrap_or(0) >= 400,
        "{very_slow}"
    );
}

#[test]
fn wait_timeout_returns_typed_error_listing_pending_requests() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/wait-network.html"));
    let started = Instant::now();
    let response = wait(
        &daemon,
        &opened.session,
        json!({ "condition": { "text": "Loaded true" }, "timeoutMs": 500 }),
    );
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(300),
        "wait returned too early: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_millis(2500),
        "wait timeout was not bounded: {elapsed:?}"
    );
    let error = error_of(response);
    assert_eq!(error.code, ErrorCode::Timeout);
    assert!(error.retryable);
    assert_eq!(error.session.as_deref(), Some(opened.session.as_str()));
    assert_eq!(error.generation, opened.generation);
    let pending = error
        .pending_requests
        .clone()
        .expect("pending requests are listed");
    assert!(
        pending.iter().any(|url| url.ends_with("/very-slow")),
        "pending: {pending:?}"
    );
    assert!(
        error.message.contains("/very-slow"),
        "message: {}",
        error.message
    );
    let envelope = serde_json::to_value(&error).expect("error envelope");
    for field in [
        "code",
        "message",
        "retryable",
        "session",
        "generation",
        "pendingRequests",
    ] {
        assert!(envelope.get(field).is_some(), "missing {field}: {envelope}");
    }
    assert_eq!(envelope["code"], "timeout");
    assert!(envelope["pendingRequests"].is_array());

    assert!(wait_until(Duration::from_millis(500), || {
        let probe = wait(
            &daemon,
            &opened.session,
            json!({ "condition": { "networkQuiet": true }, "timeoutMs": 1000 }),
        );
        probe.ok
    }));
}

#[test]
fn malformed_wait_inputs_return_typed_errors() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/fixture.html"));
    let cases = [
        (json!({}), "wait requires one of"),
        (json!({ "condition": {} }), "wait requires one of"),
        (
            json!({ "condition": { "selector": "#a", "text": "x" } }),
            "exactly one",
        ),
        (
            json!({ "condition": { "selector": "  " } }),
            "must not be empty",
        ),
        (
            json!({ "condition": { "networkQuiet": false } }),
            "networkQuiet must be true",
        ),
        (
            json!({ "condition": { "selector": "#a" }, "timeoutMs": 0 }),
            "timeoutMs",
        ),
        (
            json!({ "condition": { "selector": "#" } }),
            "invalid selector",
        ),
        (
            json!({ "condition": { "state": "1 +" } }),
            "invalid state expression",
        ),
    ];
    for (params, needle) in cases {
        let error = wait_error(&daemon, &opened.session, params.clone());
        assert_eq!(
            error.code,
            ErrorCode::MalformedRequest,
            "{params}: {error:?}"
        );
        assert!(
            error.message.contains(needle),
            "{params}: {}",
            error.message
        );
    }
    let unknown = error_of(wait(
        &daemon,
        "s999",
        json!({ "condition": { "selector": "#a" } }),
    ));
    assert_eq!(unknown.code, ErrorCode::NotFound);
    let missing = error_of(send(
        &daemon,
        verbs::WAIT,
        None,
        json!({ "condition": { "selector": "#a" } }),
    ));
    assert_eq!(missing.code, ErrorCode::MalformedRequest);
    let bad_field = error_of(wait(
        &daemon,
        &opened.session,
        json!({ "condition": { "selector": "#a" }, "bogus": true }),
    ));
    assert_eq!(bad_field.code, ErrorCode::MalformedRequest);
}

#[test]
fn wait_timeout_flag_default_is_bounded() {
    let server = FixtureServer::start();
    let (_dir, daemon) =
        start_daemon_with_args(&["--wait-timeout-ms", "150", "--wait-poll-ms", "10"]);
    let opened = open(&daemon, &server.url("/fixture.html"));
    let started = Instant::now();
    let error = error_of(wait(
        &daemon,
        &opened.session,
        json!({ "condition": { "text": "never appears" } }),
    ));
    let elapsed = started.elapsed();
    assert_eq!(error.code, ErrorCode::Timeout);
    assert!(error.message.contains("150 ms"), "{}", error.message);
    assert!(
        elapsed >= Duration::from_millis(100) && elapsed < Duration::from_millis(1500),
        "{elapsed:?}"
    );
    assert_eq!(error.pending_requests, Some(Vec::new()));
}
