use serde_json::{Value, json};
use zotaka_protocol::{ErrorCode, Request, verbs};

use crate::support::{
    FixtureServer, error_of, navigate, open, snapshot, snapshot_request, start_daemon,
};

#[test]
fn malformed_json_returns_typed_error_and_daemon_stays_up() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/fixture.html"));
    let before = snapshot(&daemon, &act.session);
    let reply = daemon.send_raw("{this is not json\n");
    assert_eq!(reply["ok"], false);
    let error = &reply["error"];
    assert_eq!(error["code"], "malformed_json");
    assert!(
        error["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    assert_eq!(error["retryable"], false);
    assert!(error["session"].is_null());
    assert_eq!(error["generation"], 0);
    assert_eq!(snapshot(&daemon, &act.session), before);
}

#[test]
fn unknown_verb_returns_typed_error_and_daemon_stays_up() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/fixture.html"));
    let before = snapshot(&daemon, &act.session);
    let response = daemon.request(&Request::new("frobnicate", None, Value::Null));
    let error = error_of(response);
    assert_eq!(error.code, ErrorCode::UnknownVerb);
    assert!(!error.retryable);
    assert_eq!(error.generation, 0);
    assert_eq!(snapshot(&daemon, &act.session), before);
}

#[test]
fn unsupported_scheme_returns_typed_error() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let response = navigate(&daemon, None, "ftp://127.0.0.1/fixture.html");
    let error = error_of(response);
    assert_eq!(error.code, ErrorCode::Unsupported);
    assert!(!error.retryable);
    assert!(error.message.contains("scheme"));
    assert_eq!(error.generation, 0);
    assert!(error.session.is_some());
    let act = open(&daemon, &server.url("/fixture.html"));
    assert_eq!(snapshot(&daemon, &act.session).title, "Zotaka Fixture");
}

#[test]
fn fetch_failure_returns_typed_error_and_daemon_stays_up() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let missing = error_of(navigate(&daemon, None, &server.url("/missing")));
    assert_eq!(missing.code, ErrorCode::FetchFailed);
    assert!(!missing.retryable);
    assert!(missing.message.contains("404"));
    let failure = error_of(navigate(&daemon, None, &server.url("/fail")));
    assert_eq!(failure.code, ErrorCode::FetchFailed);
    assert!(failure.retryable);
    assert!(failure.message.contains("500"));
    let act = open(&daemon, &server.url("/fixture.html"));
    assert_eq!(snapshot(&daemon, &act.session).title, "Zotaka Fixture");
}

#[test]
fn invalid_utf8_decodes_with_replacement_and_daemon_stays_up() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/invalid-utf8"));
    assert_eq!(act.title, "Bad \u{fffd} byte");
    let result = snapshot(&daemon, &act.session);
    assert!(
        result.snapshot.contains("bad \u{fffd} byte"),
        "{}",
        result.snapshot
    );
    let healthy = open(&daemon, &server.url("/fixture.html"));
    assert_eq!(snapshot(&daemon, &healthy.session).title, "Zotaka Fixture");
}

#[test]
fn malformed_request_params_return_typed_error() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/fixture.html"));
    let before = snapshot(&daemon, &act.session);
    let bad_snapshot = daemon.request(&Request::new(
        verbs::SNAPSHOT,
        Some(act.session.clone()),
        json!(42),
    ));
    let error = error_of(bad_snapshot);
    assert_eq!(error.code, ErrorCode::MalformedRequest);
    assert_eq!(error.session.as_deref(), Some(act.session.as_str()));
    let missing_url = daemon.request(&Request::new(
        verbs::ACT,
        None,
        json!({ "ops": [ { "op": "navigate", "args": {} } ] }),
    ));
    assert_eq!(error_of(missing_url).code, ErrorCode::MalformedRequest);
    let bad_act = daemon.request(&Request::new(
        verbs::ACT,
        Some(act.session.clone()),
        json!({ "ops": [] }),
    ));
    let bad_act_error = error_of(bad_act);
    assert_eq!(bad_act_error.code, ErrorCode::MalformedRequest);
    assert_eq!(bad_act_error.session.as_deref(), Some(act.session.as_str()));
    let unsupported_action = daemon.request(&Request::new(
        verbs::ACT,
        None,
        json!({ "ops": [ { "op": "wiggle", "ref": "e1" } ] }),
    ));
    assert_eq!(error_of(unsupported_action).code, ErrorCode::Unsupported);
    assert_eq!(snapshot(&daemon, &act.session), before);
}

#[test]
fn unknown_session_returns_not_found() {
    let (_dir, daemon) = start_daemon();
    let response = daemon.request(&snapshot_request("missing"));
    let error = error_of(response);
    assert_eq!(error.code, ErrorCode::NotFound);
    assert_eq!(error.session.as_deref(), Some("missing"));
    assert_eq!(error.generation, 0);
}
