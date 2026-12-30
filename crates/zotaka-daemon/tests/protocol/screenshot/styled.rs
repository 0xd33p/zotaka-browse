use super::*;
use crate::support::{FixtureServer, open, snapshot_geometry, start_daemon};

#[test]
fn screenshot_renders_styled_fixture_at_viewport_size_from_snapshot_boxes() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/styled.html"));
    let snap = snapshot_geometry(&daemon, &opened.session);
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
