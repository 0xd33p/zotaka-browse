mod annotate;
mod errors;
mod highlight;
mod image;
mod paint;
mod styled;

use base64::Engine as _;
use serde_json::json;
use tiny_skia::Pixmap;
use zotaka_protocol::{Request, ScreenshotResult, SnapshotResult, verbs};

use crate::support::DaemonProcess;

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
