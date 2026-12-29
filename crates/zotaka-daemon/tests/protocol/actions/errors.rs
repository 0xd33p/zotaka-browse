use super::*;

#[test]
fn post_form_submit_fires_submit_then_returns_typed_unsupported_with_state() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/actions-post.html"));
    let text = snapshot_of(&daemon, &opened.session);
    let send = find_ref(&text, "button", "Send");
    let error = error_of(act(
        &daemon,
        &opened.session,
        json!([{ "op": "click", "ref": send }]),
    ));
    assert_eq!(error.code, ErrorCode::Unsupported);
    assert!(error.message.contains("POST"), "{}", error.message);
    let state = state_of(&error);
    assert_eq!(state.url, server.url("/actions-post.html"));
    assert_eq!(state.generation, 1);
    assert!(
        state
            .delta
            .changed
            .iter()
            .any(|change| change.after.contains("submit-event-fired")),
        "{:?}",
        state.delta
    );
    assert!(snapshot_of(&daemon, &opened.session).contains("paragraph \"submit-event-fired\""));
}

#[test]
fn refs_stay_unique_after_worker_crash_and_respawn() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/actions-form.html"));
    let before = snapshot(&daemon, &opened.session);
    let old_refs = crate::support::refs_in(&before.snapshot);
    let old_save = find_ref(&before.snapshot, "button", "Save");
    let status = crate::support::session_status(&daemon, &opened.session);
    let pid = status["worker_pid"].as_i64().expect("worker pid") as i32;
    crate::support::kill_signal(pid, "9");
    assert!(crate::support::wait_until(Duration::from_secs(2), || {
        !crate::support::process_alive(pid)
    }));
    let crashed = error_of(daemon.request(&crate::support::snapshot_request(&opened.session)));
    assert_eq!(crashed.code, ErrorCode::WorkerCrashed);
    let stale = error_of(act(
        &daemon,
        &opened.session,
        json!([{ "op": "click", "ref": old_save }]),
    ));
    assert_eq!(stale.code, ErrorCode::StaleRef);
    assert_eq!(stale.generation, 0);
    let navigated = navigate(
        &daemon,
        Some(&opened.session),
        &server.url("/actions-form.html"),
    )
    .into_result::<ActResult>()
    .expect("navigate after crash");
    assert_eq!(navigated.generation, 1);
    let after = snapshot(&daemon, &opened.session);
    let new_refs = crate::support::refs_in(&after.snapshot);
    assert!(!new_refs.is_empty());
    assert!(new_refs.is_disjoint(&old_refs));
    assert!(new_refs.iter().min().unwrap() > old_refs.iter().max().unwrap());
}

#[test]
fn malformed_actions_and_arguments_return_typed_errors() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/actions-form.html"));
    let missing_ref = error_of(act(&daemon, &opened.session, json!([{ "op": "click" }])));
    assert_eq!(missing_ref.code, ErrorCode::MalformedRequest);
    let bad_ref = error_of(act(
        &daemon,
        &opened.session,
        json!([{ "op": "click", "ref": "button" }]),
    ));
    assert_eq!(bad_ref.code, ErrorCode::MalformedRequest);
    let unknown_op = error_of(act(&daemon, &opened.session, json!([{ "op": "wiggle" }])));
    assert_eq!(unknown_op.code, ErrorCode::Unsupported);
    let text = snapshot_of(&daemon, &opened.session);
    let save = find_ref(&text, "button", "Save");
    let not_editable = error_of(act(
        &daemon,
        &opened.session,
        json!([{ "op": "type", "ref": save, "args": { "text": "x" } }]),
    ));
    assert_eq!(not_editable.code, ErrorCode::Unsupported);
    let missing_text = error_of(act(
        &daemon,
        &opened.session,
        json!([{ "op": "type", "ref": find_ref(&text, "textbox", "First name"), "args": {} }]),
    ));
    assert_eq!(missing_text.code, ErrorCode::MalformedRequest);
    let bad_option = error_of(act(
        &daemon,
        &opened.session,
        json!([{ "op": "select", "ref": find_ref(&text, "combobox", "Plan"), "args": { "value": "enterprise" } }]),
    ));
    assert_eq!(bad_option.code, ErrorCode::NotFound);
}
