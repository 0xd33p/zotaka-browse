use serde_json::{Value, json};

use super::{network, wait_ok};
use crate::support::{FixtureServer, open, snapshot, start_daemon};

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
