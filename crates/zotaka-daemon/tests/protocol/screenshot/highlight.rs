use super::*;
use crate::support::{
    FixtureServer, act_result, open, session_status, snapshot_geometry, start_daemon,
};

#[test]
fn screenshot_returns_highlight_box_for_a_live_ref_without_painting_it() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/screenshot.html"));
    let snap = snapshot_geometry(&daemon, &opened.session);
    let button_line = line(&snap, "- button \"Action\"");
    let button_ref = ref_of(button_line);
    let expected = parse_box(button_line);

    let highlighted: ScreenshotResult = daemon
        .request(&Request::new(
            verbs::SCREENSHOT,
            Some(opened.session.clone()),
            json!({ "annotate": false, "highlightRef": button_ref }),
        ))
        .into_result()
        .expect("highlighted screenshot");
    let box_ = highlighted.highlight_box.expect("highlight box");
    assert_eq!(
        (box_.x, box_.y, box_.width, box_.height),
        expected,
        "highlight box must match the element layout box"
    );
    assert!(highlighted.annotations.is_empty());
    assert_eq!(session_status(&daemon, &opened.session)["paints"], 1);

    let plain = screenshot(&daemon, &opened.session, false);
    assert!(plain.highlight_box.is_none());
    assert_eq!(plain.image_base64, highlighted.image_base64);
    assert_eq!(session_status(&daemon, &opened.session)["paints"], 2);

    let stale: ScreenshotResult = daemon
        .request(&Request::new(
            verbs::SCREENSHOT,
            Some(opened.session.clone()),
            json!({ "highlightRef": "e999" }),
        ))
        .into_result()
        .expect("stale highlight screenshot");
    assert!(stale.highlight_box.is_none());

    let moved = act_result(
        &daemon,
        &opened.session,
        json!([{ "op": "navigate", "args": { "url": server.url("/styled.html") } }]),
    );
    assert!(moved.generation >= 2);
    let crossed: ScreenshotResult = daemon
        .request(&Request::new(
            verbs::SCREENSHOT,
            Some(opened.session.clone()),
            json!({ "highlightRef": button_ref }),
        ))
        .into_result()
        .expect("cross-generation highlight screenshot");
    assert!(crossed.highlight_box.is_none());
}
