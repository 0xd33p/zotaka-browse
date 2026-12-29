use base64::Engine as _;
use serde_json::{Value, json};
use tiny_skia::Pixmap;
use zotaka_protocol::{ErrorCode, Request, Response, ScreenshotResult, SnapshotResult, verbs};

use crate::support::{
    DaemonProcess, FixtureServer, act_result, daemon_status, error_of, open, session_status,
    snapshot, start_daemon,
};

fn screenshot_request(session: &str, annotate: bool) -> Request {
    Request::new(
        verbs::SCREENSHOT,
        Some(session.to_owned()),
        json!({ "annotate": annotate }),
    )
}

fn screenshot(daemon: &DaemonProcess, session: &str, annotate: bool) -> ScreenshotResult {
    let response = daemon.request(&screenshot_request(session, annotate));
    response.into_result().expect("screenshot result")
}

fn decode_png(result: &ScreenshotResult) -> Pixmap {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(result.image_base64.as_bytes())
        .expect("base64 png");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    Pixmap::decode_png(&bytes).expect("decode png")
}

fn pixel(pixmap: &Pixmap, x: u32, y: u32) -> [u8; 4] {
    let offset = ((y * pixmap.width() + x) * 4) as usize;
    let data = pixmap.data();
    [
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ]
}

fn parse_box(line: &str) -> (f32, f32, f32, f32) {
    let start = line.find("[box=").expect("box attribute") + 5;
    let rest = &line[start..];
    let end = rest.find(']').expect("box end");
    let inner = &rest[..end];
    let (position, size) = inner.split_once(' ').expect("box parts");
    let (x, y) = position.split_once(',').expect("box position");
    let (width, height) = size.split_once('x').expect("box size");
    (
        x.parse().unwrap(),
        y.parse().unwrap(),
        width.parse().unwrap(),
        height.parse().unwrap(),
    )
}

fn line<'a>(snapshot: &'a SnapshotResult, needle: &str) -> &'a str {
    snapshot
        .snapshot
        .lines()
        .find(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("missing {needle} in:\n{}", snapshot.snapshot))
}

fn ref_of(line: &str) -> String {
    let start = line.find("[ref=").expect("ref") + 5;
    let rest = &line[start..];
    let end = rest.find(']').expect("ref end");
    rest[..end].to_owned()
}

#[test]
fn screenshot_renders_styled_fixture_at_viewport_size_from_snapshot_boxes() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/styled.html"));
    let snap = snapshot(&daemon, &opened.session);
    let hero = line(&snap, "\"Hero copy\"");
    assert_eq!(parse_box(hero), (0.0, 0.0, 300.0, 120.0));
    let result = screenshot(&daemon, &opened.session, false);
    assert_eq!(result.session, opened.session);
    assert_eq!(result.url, server.url("/styled.html"));
    assert_eq!(result.title, "Styled Fixture");
    assert_eq!(result.generation, snap.generation);
    assert_eq!(result.revision, snap.revision);
    assert_eq!((result.width, result.height), (1280, 800));
    assert_eq!(result.format, "png");
    assert!(result.annotations.is_empty());
    let decoded = decode_png(&result);
    assert_eq!((decoded.width(), decoded.height()), (1280, 800));
    assert_eq!(pixel(&decoded, 1000, 700), [255, 255, 255, 255]);
    assert_eq!(pixel(&decoded, 150, 100), [240, 240, 240, 255]);
    assert_eq!(pixel(&decoded, 1, 60), [255, 0, 0, 255]);
    assert_eq!(pixel(&decoded, 150, 1), [255, 0, 0, 255]);
    let mut hero_text_pixels = 0;
    for y in 12..40 {
        for x in 12..200 {
            let p = pixel(&decoded, x, y);
            if i32::from(p[2]) > i32::from(p[0]) + 20 {
                hero_text_pixels += 1;
            }
        }
    }
    assert!(
        hero_text_pixels > 20,
        "hero text pixels: {hero_text_pixels}"
    );
    let wrapped = line(&snap, "\"Text layout has line boxes and sizes.\"");
    assert_eq!(parse_box(wrapped), (0.0, 228.0, 200.0, 40.0));
    let mut wrapped_text_pixels = 0;
    for y in 228..268 {
        for x in 0..200 {
            let p = pixel(&decoded, x, y);
            if p[0] < 160 && p[1] < 160 && p[2] < 160 {
                wrapped_text_pixels += 1;
            }
        }
    }
    assert!(
        wrapped_text_pixels > 50,
        "wrapped text pixels: {wrapped_text_pixels}"
    );
}

#[test]
fn annotated_screenshot_labels_interactive_elements_and_maps_numbers_to_refs() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/screenshot.html"));
    let snap = snapshot(&daemon, &opened.session);
    let link_line = line(&snap, "- link \"Link control\"");
    let button_line = line(&snap, "- button \"Action\"");
    let input_line = line(&snap, "- textbox \"Name field\"");
    let annotated = screenshot(&daemon, &opened.session, true);
    assert_eq!(annotated.annotations.len(), 3);
    let expected = [
        ("link", "Link control", link_line),
        ("button", "Action", button_line),
        ("textbox", "Name field", input_line),
    ];
    let decoded = decode_png(&annotated);
    for (index, (role, name, snapshot_line)) in expected.iter().enumerate() {
        let annotation = &annotated.annotations[index];
        assert_eq!(annotation.number, index as u32 + 1);
        assert_eq!(&annotation.role, role);
        assert_eq!(&annotation.name, name);
        assert_eq!(annotation.reference, ref_of(snapshot_line));
        let box_ = parse_box(snapshot_line);
        assert_eq!(
            (
                annotation.bounds.x,
                annotation.bounds.y,
                annotation.bounds.width,
                annotation.bounds.height
            ),
            box_
        );
        let badge = pixel(
            &decoded,
            annotation.bounds.x as u32 + 2,
            annotation.bounds.y as u32 + 2,
        );
        assert_eq!(badge, [211, 47, 47, 255], "badge for {annotation:?}");
    }
    let plain = screenshot(&daemon, &opened.session, false);
    assert!(plain.annotations.is_empty());
    let plain_decoded = decode_png(&plain);
    let first = &annotated.annotations[0];
    assert_ne!(
        pixel(
            &plain_decoded,
            first.bounds.x as u32 + 2,
            first.bounds.y as u32 + 2
        ),
        [211, 47, 47, 255]
    );
}

#[test]
fn image_element_renders_at_layout_box_and_fetches_only_for_screenshot() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/screenshot.html"));
    let snap = snapshot(&daemon, &opened.session);
    let image_line = line(&snap, "- img \"Pixel\"");
    let (x, y, width, height) = parse_box(image_line);
    assert_eq!((width, height), (64.0, 48.0));
    assert_eq!(session_status(&daemon, &opened.session)["paints"], 0);
    assert_eq!(daemon_status(&daemon)["metrics"]["paints"], 0);
    let network_before = daemon
        .request(&Request::new(
            verbs::NETWORK,
            Some(opened.session.clone()),
            Value::Null,
        ))
        .into_result::<Value>()
        .expect("network before");
    assert!(
        !network_before["requests"]
            .as_array()
            .expect("requests")
            .iter()
            .any(|entry| entry["kind"] == "image"),
        "{network_before}"
    );
    let result = screenshot(&daemon, &opened.session, false);
    let decoded = decode_png(&result);
    assert_eq!(
        pixel(&decoded, x as u32 + 1, y as u32 + 1),
        [0, 200, 0, 255]
    );
    assert_eq!(
        pixel(
            &decoded,
            x as u32 + width as u32 - 2,
            y as u32 + height as u32 - 2
        ),
        [0, 200, 0, 255]
    );
    assert_eq!(
        pixel(&decoded, x as u32 + width as u32 + 2, y as u32 + 2),
        [255, 255, 255, 255]
    );
    assert_eq!(session_status(&daemon, &opened.session)["paints"], 1);
    assert_eq!(daemon_status(&daemon)["metrics"]["paints"], 1);
    let network = daemon
        .request(&Request::new(
            verbs::NETWORK,
            Some(opened.session.clone()),
            Value::Null,
        ))
        .into_result::<Value>()
        .expect("network after");
    let image_requests: Vec<&Value> = network["requests"]
        .as_array()
        .expect("requests")
        .iter()
        .filter(|entry| entry["kind"] == "image")
        .collect();
    assert_eq!(image_requests.len(), 1, "{network}");
    assert!(
        image_requests[0]["url"]
            .as_str()
            .is_some_and(|url| url.ends_with("/pixel.png"))
    );
    assert_eq!(image_requests[0]["status"], 200);
    assert_eq!(image_requests[0]["bytes"], 74);
    let second = screenshot(&daemon, &opened.session, false);
    assert_eq!(second.annotations.len(), 0);
    assert_eq!(session_status(&daemon, &opened.session)["paints"], 2);
    assert_eq!(daemon_status(&daemon)["metrics"]["paints"], 2);
}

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
fn screenshot_rejects_malformed_params_and_missing_sessions_with_typed_errors() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/fixture.html"));
    let missing_session = daemon.request(&Request::new(
        verbs::SCREENSHOT,
        None,
        json!({ "annotate": false }),
    ));
    let error = error_of(missing_session);
    assert_eq!(error.code, ErrorCode::MalformedRequest);

    let unknown_session = daemon.request(&Request::new(
        verbs::SCREENSHOT,
        Some("s999".to_owned()),
        json!({ "annotate": false }),
    ));
    let error = error_of(unknown_session);
    assert_eq!(error.code, ErrorCode::NotFound);
    assert_eq!(error.session.as_deref(), Some("s999"));

    let bad_type = daemon.request(&Request::new(
        verbs::SCREENSHOT,
        Some(opened.session.clone()),
        json!({ "annotate": "yes" }),
    ));
    let error = error_of(bad_type);
    assert_eq!(error.code, ErrorCode::MalformedRequest);

    let unknown_field = daemon.request(&Request::new(
        verbs::SCREENSHOT,
        Some(opened.session.clone()),
        json!({ "annotate": true, "extra": 1 }),
    ));
    let error = error_of(unknown_field);
    assert_eq!(error.code, ErrorCode::MalformedRequest);

    let null_params = daemon.request(&Request::new(
        verbs::SCREENSHOT,
        Some(opened.session.clone()),
        Value::Null,
    ));
    let result: ScreenshotResult = null_params
        .into_result::<ScreenshotResult>()
        .expect("null params");
    assert!(result.annotations.is_empty());
    assert_eq!((result.width, result.height), (1280, 800));
    let response: Response = daemon.request(&screenshot_request(&opened.session, false));
    assert!(response.ok);
}
