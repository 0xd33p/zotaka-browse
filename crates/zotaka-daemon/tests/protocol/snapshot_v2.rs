use serde_json::{Value, json};
use zotaka_protocol::{ErrorCode, Request, SnapshotResult, estimate_tokens, verbs};

use crate::support::{
    FixtureServer, act_result, error_of, find_ref, open, snapshot, snapshot_geometry,
    snapshot_with, start_daemon,
};

#[test]
fn snapshot_options_validate_geometry_and_max_tokens() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/fixture.html"));
    let zero = daemon.request(&Request::new(
        verbs::SNAPSHOT,
        Some(opened.session.clone()),
        json!({ "maxTokens": 0 }),
    ));
    let error = error_of(zero);
    assert_eq!(error.code, ErrorCode::MalformedRequest);
    assert!(error.message.contains("maxTokens"), "{}", error.message);
    for params in [
        json!({ "geometry": "yes" }),
        json!({ "max_tokens": 100 }),
        json!({ "bogus": true }),
    ] {
        let response = daemon.request(&Request::new(
            verbs::SNAPSHOT,
            Some(opened.session.clone()),
            params.clone(),
        ));
        let error = error_of(response);
        assert_eq!(
            error.code,
            ErrorCode::MalformedRequest,
            "{params}: {error:?}"
        );
    }
}

#[test]
fn duplicate_parent_child_names_are_deduplicated_over_protocol() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/find.html"));
    let snap = snapshot(&daemon, &opened.session);
    assert_eq!(
        snap.snapshot.matches("\"Settings\"").count(),
        1,
        "{}",
        snap.snapshot
    );
    assert!(
        snap.snapshot
            .contains("- heading \"Settings\" [level=2] [ref=e"),
        "{}",
        snap.snapshot
    );
    assert!(
        snap.snapshot.contains("- region [ref=e"),
        "{}",
        snap.snapshot
    );
    let save = find_ref(&snap.snapshot, "button", "Save changes");
    act_result(
        &daemon,
        &opened.session,
        json!([{ "op": "hover", "ref": save }]),
    );
}

#[test]
fn table_600_stays_within_max_tokens_budget_and_refs_stay_actionable() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/table-600.html"));
    let full = snapshot(&daemon, &opened.session);
    assert!(!full.truncated);
    assert!(full.estimated_tokens > 2000, "{}", full.estimated_tokens);
    assert!(full.snapshot.contains("Row 600"));

    let budget = 2000;
    let trimmed = snapshot_with(&daemon, &opened.session, json!({ "maxTokens": budget }));
    assert!(trimmed.truncated);
    assert!(
        trimmed.estimated_tokens <= budget as u64,
        "estimated {} over budget",
        trimmed.estimated_tokens
    );
    assert_eq!(trimmed.estimated_tokens, estimate_tokens(&trimmed.snapshot));
    assert!(trimmed.snapshot.len() < full.snapshot.len());
    assert!(trimmed.snapshot.contains("Row 001"), "{}", trimmed.snapshot);
    assert!(!trimmed.snapshot.contains("Row 600"));
    assert!(
        trimmed.snapshot.contains("- heading \"Table 600\""),
        "{}",
        trimmed.snapshot
    );
    let link = find_ref(&trimmed.snapshot, "link", "Back to fixture");
    let navigated = act_result(
        &daemon,
        &opened.session,
        json!([{ "op": "click", "ref": link }]),
    );
    assert_eq!(navigated.url, server.url("/fixture.html"));
    assert_eq!(navigated.generation, 2);
}

#[test]
fn incomplete_snapshot_reports_reasons_and_warning_through_protocol() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/incomplete.html"));
    let snap = snapshot(&daemon, &opened.session);
    let incomplete = snap.incomplete.as_ref().expect("incomplete reasons");
    assert_eq!(incomplete.reasons, vec!["canvas", "iframe", "shadow-root"]);
    assert!(
        snap.snapshot
            .contains("warning: snapshot incomplete: canvas, iframe, shadow-root"),
        "{}",
        snap.snapshot
    );
    let value = serde_json::to_value(&snap).expect("snapshot json");
    assert_eq!(
        value["incomplete"]["reasons"],
        json!(["canvas", "iframe", "shadow-root"])
    );
    assert_eq!(value["truncated"], false);
    assert_eq!(value["estimatedTokens"], snap.estimated_tokens);

    let complete = open(&daemon, &server.url("/fixture.html"));
    let complete_snap = snapshot(&daemon, &complete.session);
    assert!(complete_snap.incomplete.is_none());
    let complete_value = serde_json::to_value(&complete_snap).expect("snapshot json");
    assert!(complete_value.get("incomplete").is_none());
}

#[test]
fn front_page_default_snapshot_is_at_most_a_quarter_of_geometry_output() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/front-page.html"));
    let default = snapshot(&daemon, &opened.session);
    let geometry = snapshot_geometry(&daemon, &opened.session);
    assert!(!default.snapshot.contains("[style="));
    assert!(!default.snapshot.contains("[box="));
    assert!(geometry.snapshot.contains("[style="));
    assert!(geometry.snapshot.contains("[box="));
    assert!(
        default.snapshot.len() * 4 <= geometry.snapshot.len(),
        "default {} bytes vs geometry {} bytes",
        default.snapshot.len(),
        geometry.snapshot.len()
    );
}

#[test]
fn delta_and_revision_baselines_use_the_new_default_format() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let url = server.url("/screenshot.html");
    let opened = open(&daemon, &url);
    let baseline = snapshot(&daemon, &opened.session);
    assert!(!baseline.snapshot.contains("[style="));
    assert!(!baseline.snapshot.contains("[box="));
    assert_eq!(baseline.revision, opened.revision);
    let geometry = snapshot_geometry(&daemon, &opened.session);
    assert_eq!(geometry.revision, baseline.revision);
    assert!(geometry.snapshot.contains("[style="));
    let repeated = snapshot(&daemon, &opened.session);
    assert_eq!(repeated, baseline);

    let moved = act_result(
        &daemon,
        &opened.session,
        json!([{ "op": "navigate", "args": { "url": url } }]),
    );
    assert!(moved.revision > baseline.revision);
    assert!(!moved.delta.added.is_empty());
    for line in &moved.delta.added {
        assert!(!line.contains("[style="), "{line}");
        assert!(!line.contains("[box="), "{line}");
        assert!(!line.contains("[lines="), "{line}");
    }
    let after: SnapshotResult = snapshot(&daemon, &opened.session);
    assert_eq!(after.revision, moved.revision);
    assert!(!after.snapshot.contains("[style="));
    let value: Value = serde_json::to_value(&after).expect("snapshot value");
    assert_eq!(value["estimatedTokens"], after.estimated_tokens);
}
