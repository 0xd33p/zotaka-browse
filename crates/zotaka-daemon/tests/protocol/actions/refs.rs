use super::*;

#[test]
fn stale_refs_from_previous_generation_fail_and_refs_never_recycle() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/actions-form.html"));
    let before = snapshot(&daemon, &opened.session);
    let old_ref = find_ref(&before.snapshot, "button", "Save");
    let old_refs = crate::support::refs_in(&before.snapshot);
    let navigated = navigate(&daemon, Some(&opened.session), &server.url("/fixture.html"))
        .into_result::<ActResult>()
        .expect("navigate");
    assert_eq!(navigated.generation, 2);
    let response = act(
        &daemon,
        &opened.session,
        json!([{ "op": "click", "ref": old_ref }]),
    );
    let error = error_of(response);
    assert_eq!(error.code, ErrorCode::StaleRef);
    assert_eq!(error.generation, 2);
    assert_eq!(error.session.as_deref(), Some(opened.session.as_str()));
    assert!(error.message.contains(&old_ref), "{}", error.message);
    let state = state_of(&error);
    assert_eq!(state.generation, 2);
    assert_eq!(state.url, server.url("/fixture.html"));
    assert_eq!(state.title, "Zotaka Fixture");
    let after = snapshot(&daemon, &opened.session);
    let new_refs = crate::support::refs_in(&after.snapshot);
    assert!(!new_refs.is_empty());
    assert!(new_refs.is_disjoint(&old_refs));
    assert!(new_refs.iter().min().unwrap() > old_refs.iter().max().unwrap());

    let details = open(&daemon, &server.url("/actions-delta.html"));
    let details_text = snapshot_of(&daemon, &details.session);
    let gone_ref = find_ref(&details_text, "listitem", "Gone");
    let remove_ref = find_ref(&details_text, "button", "Remove item");
    let removed = act_ok(
        &daemon,
        &details.session,
        json!([{ "op": "click", "ref": remove_ref }]),
    );
    assert_eq!(removed.generation, 1);
    let detached = error_of(act(
        &daemon,
        &details.session,
        json!([{ "op": "click", "ref": gone_ref }]),
    ));
    assert_eq!(detached.code, ErrorCode::StaleRef);
    assert_eq!(detached.generation, 1);
    assert!(state_of(&detached).url.ends_with("/actions-delta.html"));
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
fn worker_crash_during_action_keeps_pre_crash_generation() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/actions-form.html"));
    let text = snapshot_of(&daemon, &opened.session);
    let save = find_ref(&text, "button", "Save");
    let status = crate::support::session_status(&daemon, &opened.session);
    let pid = status["worker_pid"].as_i64().expect("worker pid") as i32;
    crate::support::kill_signal(pid, "9");
    assert!(crate::support::wait_until(Duration::from_secs(2), || {
        !crate::support::process_alive(pid)
    }));
    let error = error_of(act(
        &daemon,
        &opened.session,
        json!([{ "op": "click", "ref": save }]),
    ));
    assert_eq!(error.code, ErrorCode::WorkerCrashed);
    assert!(error.retryable);
    assert_eq!(error.session.as_deref(), Some(opened.session.as_str()));
    assert_eq!(error.generation, 1);
    assert!(error.state.is_none());
    let recovered = crate::support::session_status(&daemon, &opened.session);
    assert_eq!(recovered["generation"], 0);
    let retried = snapshot_of(&daemon, &opened.session);
    assert!(retried.contains("generation: 0"));
}
