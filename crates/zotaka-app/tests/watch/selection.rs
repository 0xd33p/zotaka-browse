use std::time::Duration;

use serde_json::json;
use zotaka_app::model::WatchStatus;
use zotaka_app::watch::Watcher;

use super::{act_ok, wait_frame};
use crate::support::{Daemon, FixtureServer, ref_of, snapshot, snapshot_line, wait_until};

#[test]
fn switching_selection_resets_timeline_frames_and_highlight() {
    let server = FixtureServer::start();
    let daemon = Daemon::start();
    let client = daemon.client();
    let first = act_ok(
        &client,
        None,
        json!([{ "op": "navigate", "args": { "url": server.url("/app.html") } }]),
    );
    let snap = snapshot(&client, &first.session);
    let button_ref = ref_of(snapshot_line(&snap.snapshot, "button", "Run Action"));
    let watcher = Watcher::spawn(
        daemon.socket_path().to_path_buf(),
        Some(first.session.clone()),
    );
    let first_frame = wait_frame(watcher.frames(), Duration::from_secs(6), |_| true);
    assert_eq!(first_frame.session, first.session);
    assert!(wait_until(Duration::from_secs(3), || {
        watcher.shared().watch().timeline.rows.len() == 1
    }));
    let clicked = act_ok(
        &client,
        Some(&first.session),
        json!([{ "op": "click", "ref": button_ref }]),
    );
    let highlighted = wait_frame(watcher.frames(), Duration::from_secs(6), |frame| {
        frame.revision == clicked.revision && frame.highlight.is_some()
    });
    assert!(highlighted.highlight.is_some());

    let second = act_ok(
        &client,
        None,
        json!([{ "op": "navigate", "args": { "url": server.url("/next.html") } }]),
    );
    assert_ne!(second.session, first.session);
    assert!(wait_until(Duration::from_secs(3), || {
        watcher.shared().sessions().len() == 2
    }));
    watcher.select(Some(second.session.clone()));
    let reset = watcher.shared().watch();
    assert_eq!(reset.session.as_deref(), Some(second.session.as_str()));
    assert_eq!(reset.status, WatchStatus::Connecting);
    assert!(reset.timeline.rows.is_empty());
    assert_eq!(reset.timeline.highlight_ref, None);
    assert!(watcher.frames().take().is_none());
    let second_frame = wait_frame(watcher.frames(), Duration::from_secs(6), |frame| {
        frame.session == second.session
    });
    assert!(second_frame.highlight.is_none());
    assert!(wait_until(Duration::from_secs(3), || {
        let view = watcher.shared().watch();
        view.session.as_deref() == Some(second.session.as_str())
            && view.status == WatchStatus::Live
            && view.timeline.rows.len() == 1
            && view.timeline.rows[0].name == "Second Page"
    }));

    watcher.select(None);
    let cleared = watcher.shared().watch();
    assert!(cleared.session.is_none());
    assert_eq!(cleared.status, WatchStatus::Idle);
    assert!(cleared.timeline.rows.is_empty());
    assert!(watcher.frames().take().is_none());
    assert!(wait_until(Duration::from_secs(3), || {
        watcher.shared().watch().status == WatchStatus::Idle
    }));
}
