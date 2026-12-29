use serde_json::{Value, json};
use zotaka_protocol::{Request, verbs};

use super::*;
use crate::support::{
    FixtureServer, act_result, daemon_status, find_ref, open, session_status, snapshot,
    start_daemon,
};

#[test]
fn snapshot_and_act_never_paint_and_screenshot_keeps_revision_and_baseline() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let url = server.url("/styled.html");
    let opened = open(&daemon, &url);
    let first = snapshot(&daemon, &opened.session);
    assert_eq!(session_status(&daemon, &opened.session)["paints"], 0);
    assert_eq!(daemon_status(&daemon)["metrics"]["paints"], 0);
    let shot = screenshot(&daemon, &opened.session, false);
    assert_eq!(shot.revision, first.revision);
    assert_eq!(session_status(&daemon, &opened.session)["paints"], 1);
    let after = snapshot(&daemon, &opened.session);
    assert_eq!(after.revision, first.revision);
    assert_eq!(after.snapshot, first.snapshot);
    assert_eq!(session_status(&daemon, &opened.session)["paints"], 1);
    let navigated = act_result(
        &daemon,
        &opened.session,
        json!([{ "op": "navigate", "args": { "url": url } }]),
    );
    assert_eq!(navigated.revision, first.revision + 1);
    assert_eq!(session_status(&daemon, &opened.session)["paints"], 1);
    assert_eq!(daemon_status(&daemon)["metrics"]["paints"], 1);
    let again = snapshot(&daemon, &opened.session);
    assert_eq!(session_status(&daemon, &opened.session)["paints"], 1);
    let second = screenshot(&daemon, &opened.session, false);
    assert_eq!(second.revision, again.revision);
    assert_eq!(session_status(&daemon, &opened.session)["paints"], 2);
    assert_eq!(daemon_status(&daemon)["metrics"]["paints"], 2);
}

#[test]
fn act_and_snapshot_alone_leave_paints_zero_on_image_page() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/screenshot.html"));
    let snap = snapshot(&daemon, &opened.session);
    let button_ref = find_ref(&snap.snapshot, "button", "Action");
    let acted = act_result(
        &daemon,
        &opened.session,
        json!([{ "op": "click", "ref": button_ref }]),
    );
    assert_eq!(acted.revision, snap.revision + 1);
    let _ = snapshot(&daemon, &opened.session);
    assert_eq!(session_status(&daemon, &opened.session)["paints"], 0);
    assert_eq!(daemon_status(&daemon)["metrics"]["paints"], 0);
    let network = daemon
        .request(&Request::new(
            verbs::NETWORK,
            Some(opened.session.clone()),
            Value::Null,
        ))
        .into_result::<Value>()
        .expect("network");
    assert!(
        !network["requests"]
            .as_array()
            .expect("requests")
            .iter()
            .any(|entry| entry["kind"] == "image"),
        "{network}"
    );
    let shot = screenshot(&daemon, &opened.session, false);
    assert_eq!(shot.annotations.len(), 0);
    assert_eq!(session_status(&daemon, &opened.session)["paints"], 1);
}
