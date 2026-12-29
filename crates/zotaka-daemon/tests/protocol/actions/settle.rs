use super::*;

#[test]
fn slow_fetch_action_waits_for_fetch_and_quiet_window() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/actions-slow.html"));
    let text = snapshot_of(&daemon, &opened.session);
    let slow = find_ref(&text, "button", "Load slowly");
    let started = Instant::now();
    let result = act_ok(
        &daemon,
        &opened.session,
        json!([{ "op": "click", "ref": slow }]),
    );
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(230),
        "settle returned too early: {elapsed:?}"
    );
    assert!(result.settled, "{result:?}");
    assert!(result.pending_requests.is_empty());
    assert!(result.page_errors.is_empty(), "{:?}", result.page_errors);
    assert!(
        result
            .delta
            .changed
            .iter()
            .any(|change| change.after.contains("done=true")),
        "{:?}",
        result.delta
    );
    assert!(snapshot_of(&daemon, &opened.session).contains("paragraph \"done=true\""));

    let fast_page = open(&daemon, &server.url("/actions-delta.html"));
    let fast_text = snapshot_of(&daemon, &fast_page.session);
    let change = find_ref(&fast_text, "button", "Change status");
    let fast_started = Instant::now();
    let fast = act_ok(
        &daemon,
        &fast_page.session,
        json!([{ "op": "click", "ref": change }]),
    );
    let fast_elapsed = fast_started.elapsed();
    assert!(fast.settled);
    assert!(
        fast_elapsed >= Duration::from_millis(80),
        "fast action skipped the quiet window: {fast_elapsed:?}"
    );
    assert!(
        fast_elapsed < Duration::from_millis(1500),
        "fast action took too long: {fast_elapsed:?}"
    );
}

#[test]
fn settle_is_bounded_by_timeout_and_reports_unsettled() {
    let server = FixtureServer::start();
    let (_dir, daemon) =
        start_daemon_with_args(&["--settle-quiet-ms", "200", "--settle-timeout-ms", "30"]);
    let opened = open(&daemon, &server.url("/fixture.html"));
    assert!(
        !opened.settled,
        "settle timeout should win over quiet window"
    );
    assert!(opened.pending_requests.is_empty());
    assert_eq!(opened.title, "Zotaka Fixture");
    assert_eq!(snapshot(&daemon, &opened.session).title, "Zotaka Fixture");
}
