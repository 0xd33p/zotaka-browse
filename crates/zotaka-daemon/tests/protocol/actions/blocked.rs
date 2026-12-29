use super::*;

#[test]
fn covered_and_disabled_targets_fail_typed_and_batches_stop_with_state_reached() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/actions-blocked.html"));
    let text = snapshot_of(&daemon, &opened.session);
    let covered = find_ref(&text, "button", "Covered action");
    let disabled = find_ref(&text, "button", "Disabled action");
    let aria = find_ref(&text, "button", "Aria disabled");
    let fieldset = find_ref(&text, "button", "Fieldset disabled");
    let disabled_input = find_ref(&text, "textbox", "Disabled input");
    let normal = find_ref(&text, "button", "Normal action");

    let covered_error = error_of(act(
        &daemon,
        &opened.session,
        json!([{ "op": "click", "ref": covered }]),
    ));
    assert_eq!(covered_error.code, ErrorCode::Covered);
    assert!(
        covered_error.message.contains("covered"),
        "{}",
        covered_error.message
    );
    assert_eq!(
        covered_error.session.as_deref(),
        Some(opened.session.as_str())
    );
    assert_eq!(state_of(&covered_error).title, "Actions Blocked");

    for reference in [&disabled, &aria, &fieldset] {
        let error = error_of(act(
            &daemon,
            &opened.session,
            json!([{ "op": "click", "ref": reference }]),
        ));
        assert_eq!(error.code, ErrorCode::Disabled, "ref {reference}");
        assert!(error.state.is_some());
    }
    let type_error = error_of(act(
        &daemon,
        &opened.session,
        json!([{ "op": "type", "ref": disabled_input, "args": { "text": "x" } }]),
    ));
    assert_eq!(type_error.code, ErrorCode::Disabled);

    let normal_result = act_ok(
        &daemon,
        &opened.session,
        json!([{ "op": "click", "ref": normal }]),
    );
    assert_eq!(normal_result.title, "Actions Blocked");
    assert_eq!(normal_result.generation, 1);
    assert!(normal_result.url.ends_with("/actions-blocked.html"));
    assert!(
        normal_result
            .delta
            .changed
            .iter()
            .any(|change| change.before.contains("Before") || change.before.contains("idle")),
        "{:?}",
        normal_result.delta
    );
    assert!(snapshot_of(&daemon, &opened.session).contains("paragraph \"normal-clicked\""));

    let fresh = open(&daemon, &server.url("/actions-blocked.html"));
    let fresh_text = snapshot_of(&daemon, &fresh.session);
    let fresh_normal = find_ref(&fresh_text, "button", "Normal action");
    let fresh_covered = find_ref(&fresh_text, "button", "Covered action");
    let baseline = snapshot(&daemon, &fresh.session);
    let stopped = error_of(act(
        &daemon,
        &fresh.session,
        json!([
            { "op": "click", "ref": fresh_normal },
            { "op": "click", "ref": fresh_covered },
            { "op": "click", "ref": fresh_normal }
        ]),
    ));
    assert_eq!(stopped.code, ErrorCode::Covered);
    assert_eq!(stopped.generation, 1);
    let reached = state_of(&stopped);
    assert_eq!(reached.url, server.url("/actions-blocked.html"));
    assert_eq!(reached.title, "Actions Blocked");
    assert_eq!(reached.generation, 1);
    assert!(reached.revision > baseline.revision);
    assert_eq!(reached.delta.previous_revision, Some(baseline.revision));
    let changed = reached
        .delta
        .changed
        .iter()
        .find(|change| change.after.contains("normal-clicked"))
        .expect("status change in reached state delta");
    assert!(changed.before.contains("idle"), "{:?}", changed);
    assert!(reached.settled);
    let after = snapshot_of(&daemon, &fresh.session);
    let status_line = after
        .lines()
        .find(|line| line.contains("paragraph") && line.contains("paragraph \"normal-clicked\""))
        .expect("normal click applied before stop");
    assert!(status_line.contains("normal-clicked"));

    let fresh2 = open(&daemon, &server.url("/actions-blocked.html"));
    let fresh2_text = snapshot_of(&daemon, &fresh2.session);
    let ahead_covered = find_ref(&fresh2_text, "button", "Covered action");
    let ahead_normal = find_ref(&fresh2_text, "button", "Normal action");
    let stopped_first = error_of(act(
        &daemon,
        &fresh2.session,
        json!([
            { "op": "click", "ref": ahead_covered },
            { "op": "click", "ref": ahead_normal }
        ]),
    ));
    assert_eq!(stopped_first.code, ErrorCode::Covered);
    assert!(state_of(&stopped_first).delta.changed.is_empty());
    assert!(!snapshot_of(&daemon, &fresh2.session).contains("normal-clicked"));
}
