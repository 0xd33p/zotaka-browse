use std::time::Duration;

use serde_json::json;
use zotaka_app::model::WatchStatus;
use zotaka_app::watch::Watcher;

use super::{act_ok, wait_frame};
use crate::support::{
    Daemon, FixtureServer, box_of, geometry_snapshot, ref_of, session_status, snapshot_line,
    wait_until,
};

#[test]
fn watcher_lists_sessions_then_renders_timeline_highlight_and_frames() {
    let server = FixtureServer::start();
    let daemon = Daemon::start();
    let client = daemon.client();
    let opened = act_ok(
        &client,
        None,
        json!([{ "op": "navigate", "args": { "url": server.url("/app.html") } }]),
    );
    let session = opened.session.clone();
    let mut watcher = Watcher::spawn(daemon.socket_path().to_path_buf(), None);
    assert!(wait_until(Duration::from_secs(3), || {
        watcher.shared().sessions().iter().any(|summary| {
            summary.id == session
                && summary.url() == server.url("/app.html")
                && summary.title() == "Watch Fixture"
                && summary.revision() == opened.revision
                && summary.generation() == opened.generation
        })
    }));
    std::thread::sleep(Duration::from_millis(650));
    assert_eq!(session_status(&client, &session)["paints"], 0);

    let snap = geometry_snapshot(&client, &session);
    let button_line = snapshot_line(&snap.snapshot, "button", "Run Action");
    let button_ref = ref_of(button_line);
    let button_box = box_of(button_line);
    watcher.select(Some(session.clone()));
    let first = wait_frame(watcher.frames(), Duration::from_secs(6), |_| true);
    assert_eq!(first.session, session);
    assert_eq!(first.image.width, 1280);
    assert_eq!(first.image.height, 800);
    assert_eq!(first.image.rgba.len(), 1280 * 800 * 4);
    assert!(first.highlight.is_none());
    assert_eq!(first.revision, opened.revision);
    let border = first.image.pixel(40, 40).expect("card border pixel");
    assert_eq!(
        border,
        [51, 85, 119, 255],
        "styled card border should render"
    );
    let button_pixel = first
        .image
        .pixel(button_box.0 as u32 + 4, button_box.1 as u32 + 4)
        .expect("button pixel");
    assert_eq!(
        button_pixel,
        [34, 102, 204, 255],
        "button background should render"
    );
    assert!(wait_until(Duration::from_secs(3), || {
        let view = watcher.shared().watch();
        view.status == WatchStatus::Live
            && view.timeline.rows.len() == 1
            && view.revision == opened.revision
    }));
    let view = watcher.shared().watch();
    let nav = &view.timeline.rows[0];
    assert_eq!(nav.op, "navigate");
    assert_eq!(nav.role, "page");
    assert_eq!(nav.name, "Watch Fixture");
    assert_eq!(nav.url, server.url("/app.html"));
    assert_eq!(nav.status, "ok");
    assert!(nav.ok);

    let clicked = act_ok(
        &client,
        Some(&session),
        json!([{ "op": "click", "ref": button_ref }]),
    );
    assert!(clicked.revision > opened.revision);
    assert!(wait_until(Duration::from_secs(6), || {
        let view = watcher.shared().watch();
        view.revision == clicked.revision
            && view.timeline.rows.len() == 2
            && view.frame_revision == Some(clicked.revision)
    }));
    let view = watcher.shared().watch();
    let row = &view.timeline.rows[1];
    assert_eq!(row.op, "click");
    assert_eq!(row.reference.as_deref(), Some(button_ref.as_str()));
    assert_eq!(row.role, "button");
    assert_eq!(row.name, "Run Action");
    assert_eq!(row.url, server.url("/app.html"));
    assert!(row.ok);
    assert_eq!(row.status, "ok");
    assert!(row.duration_ms >= 1, "duration {}ms", row.duration_ms);
    assert_eq!(view.generation, clicked.generation);
    let clicked_frame = wait_frame(watcher.frames(), Duration::from_secs(3), |frame| {
        frame.revision == clicked.revision
    });
    let bounds = clicked_frame
        .highlight
        .expect("highlight box on acted element");
    assert_eq!(
        (bounds.x, bounds.y, bounds.width, bounds.height),
        button_box
    );
    let button_pixel = clicked_frame
        .image
        .pixel(bounds.x as u32 + 4, bounds.y as u32 + 4)
        .expect("button pixel");
    assert!(
        button_pixel[2] > button_pixel[0],
        "button background should be blue, got {button_pixel:?}"
    );

    let moved = act_ok(
        &client,
        Some(&session),
        json!([{ "op": "navigate", "args": { "url": server.url("/next.html") } }]),
    );
    assert!(wait_until(Duration::from_secs(6), || {
        let view = watcher.shared().watch();
        view.revision == moved.revision
            && view.timeline.rows.len() == 3
            && view.frame_revision == Some(moved.revision)
    }));
    let view = watcher.shared().watch();
    let last = view.timeline.rows.last().expect("navigate row");
    assert_eq!(last.op, "navigate");
    assert_eq!(last.role, "page");
    assert_eq!(last.name, "Second Page");
    assert_eq!(last.url, server.url("/next.html"));
    assert_eq!(last.status, "ok");
    assert_eq!(view.timeline.highlight_ref, None);
    let moved_frame = wait_frame(watcher.frames(), Duration::from_secs(3), |frame| {
        frame.revision == moved.revision
    });
    assert!(moved_frame.highlight.is_none());
    assert!(
        session_status(&client, &session)["paints"]
            .as_u64()
            .expect("paints")
            >= 3
    );

    watcher.stop();
    let paints_after_stop = session_status(&client, &session)["paints"]
        .as_u64()
        .expect("paints");
    let _ = act_ok(
        &client,
        Some(&session),
        json!([{ "op": "navigate", "args": { "url": server.url("/app.html") } }]),
    );
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(
        session_status(&client, &session)["paints"]
            .as_u64()
            .expect("paints"),
        paints_after_stop
    );
}
