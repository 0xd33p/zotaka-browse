use std::time::{Duration, Instant};

use serde_json::json;
use zotaka_protocol::{ErrorCode, verbs};

use super::{send, wait, wait_error};
use crate::support::{
    FixtureServer, error_of, open, snapshot, start_daemon, start_daemon_with_args, wait_until,
};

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
fn state_runtime_throw_is_a_typed_page_error_and_times_out() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/fixture.html"));
    let error = error_of(wait(
        &daemon,
        &opened.session,
        json!({
            "condition": { "state": "(() => { throw new Error('state boom'); })()" },
            "timeoutMs": 120
        }),
    ));
    assert_eq!(error.code, ErrorCode::Timeout);
    let page = snapshot(&daemon, &opened.session);
    let recorded = page
        .page_errors
        .iter()
        .find(|page_error| page_error.message.contains("state boom"))
        .expect("runtime throw recorded as page error");
    assert_eq!(recorded.kind.as_name(), "exception");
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
