use serde_json::Value;
use zotaka_protocol::{Request, verbs};

use super::*;
use crate::support::{
    FixtureServer, daemon_status, open, session_status, snapshot_geometry, start_daemon,
};

#[test]
fn image_element_renders_at_layout_box_and_fetches_only_for_screenshot() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/screenshot.html"));
    let snap = snapshot_geometry(&daemon, &opened.session);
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
fn oversized_image_is_skipped_before_shipping_and_not_charged_to_disk() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/screenshot-oversized.html"));
    let snap = snapshot_geometry(&daemon, &opened.session);
    let image_line = line(&snap, "- img \"Oversized\"");
    let (x, y, width, height) = parse_box(image_line);
    let result = screenshot(&daemon, &opened.session, false);
    let decoded = decode_png(&result);
    assert_eq!(
        pixel(
            &decoded,
            x as u32 + width as u32 / 2,
            y as u32 + height as u32 / 2
        ),
        [255, 255, 255, 255]
    );
    let network = daemon
        .request(&Request::new(
            verbs::NETWORK,
            Some(opened.session.clone()),
            Value::Null,
        ))
        .into_result::<Value>()
        .expect("network");
    let image_requests: Vec<&Value> = network["requests"]
        .as_array()
        .expect("requests")
        .iter()
        .filter(|entry| entry["kind"] == "image")
        .collect();
    assert_eq!(image_requests.len(), 1, "{network}");
    assert_eq!(image_requests[0]["status"], 0);
    assert_eq!(image_requests[0]["bytes"], 0);
    assert!(
        image_requests[0]["error"]
            .as_str()
            .is_some_and(|error| error.contains("2097152")),
        "{network}"
    );
    let status = session_status(&daemon, &opened.session);
    assert!(
        status["disk_bytes"].as_u64().expect("disk bytes") < 1024 * 1024,
        "{status}"
    );
    assert_eq!(status["paints"], 1);
}
