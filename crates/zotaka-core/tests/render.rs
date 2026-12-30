use tiny_skia::Pixmap;
use zotaka_core::Page;
use zotaka_protocol::SnapshotOptions;

const STYLED: &str = include_str!("../../zotaka-daemon/tests/fixtures/styled.html");
const SCREENSHOT: &str = include_str!("../../zotaka-daemon/tests/fixtures/screenshot.html");
const PIXEL_PNG: &[u8] = include_bytes!("../../zotaka-daemon/tests/fixtures/pixel.png");

fn page_with(url: &str, html: &str) -> Page {
    let mut page = Page::new();
    page.load(url, html.as_bytes()).unwrap();
    page
}

fn geometry_options() -> SnapshotOptions {
    SnapshotOptions {
        geometry: true,
        ..SnapshotOptions::default()
    }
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

fn line<'a>(snapshot: &'a str, needle: &str) -> &'a str {
    snapshot
        .lines()
        .find(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("missing {needle} in:\n{snapshot}"))
}

fn parse_box(line: &str) -> (f32, f32, f32, f32) {
    let start = line.find("[box=").expect("box") + 5;
    let rest = &line[start..];
    let end = rest.find(']').expect("box end");
    let inner = &rest[..end];
    let (position, size) = inner.split_once(' ').expect("box parts");
    let (x, y) = position.split_once(',').expect("position");
    let (width, height) = size.split_once('x').expect("size");
    (
        x.parse().unwrap(),
        y.parse().unwrap(),
        width.parse().unwrap(),
        height.parse().unwrap(),
    )
}

fn parse_ref(line: &str) -> String {
    let start = line.find("[ref=").expect("ref") + 5;
    let rest = &line[start..];
    let end = rest.find(']').expect("ref end");
    rest[..end].to_owned()
}

#[test]
fn styled_fixture_renders_backgrounds_borders_and_text_on_box_positions() {
    let mut page = page_with("http://127.0.0.1:9/styled.html", STYLED);
    let snapshot = page.snapshot(&geometry_options()).unwrap();
    let hero = line(&snapshot.text, "\"Hero copy\"");
    assert_eq!(parse_box(hero), (0.0, 0.0, 300.0, 120.0));
    let mut no_images =
        |_: &str| -> Result<Vec<u8>, String> { Err("no images in this fixture".to_owned()) };
    let result = page.screenshot(false, None, &mut no_images).unwrap();
    assert_eq!((result.width, result.height), (1280, 800));
    assert!(result.annotations.is_empty());
    assert_eq!(&result.png[..8], b"\x89PNG\r\n\x1a\n");
    let decoded = Pixmap::decode_png(&result.png).unwrap();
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
    let wrapped = line(&snapshot.text, "\"Text layout has line boxes and sizes.\"");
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
fn annotated_screenshot_maps_interactive_refs_and_draws_badges_on_boxes() {
    let mut page = page_with("http://127.0.0.1:9/screenshot.html", SCREENSHOT);
    let snapshot = page.snapshot(&geometry_options()).unwrap();
    let link_line = line(&snapshot.text, "- link \"Link control\"");
    let button_line = line(&snapshot.text, "- button \"Action\"");
    let input_line = line(&snapshot.text, "- textbox \"Name field\"");
    let mut fetch = |url: &str| -> Result<Vec<u8>, String> {
        assert!(url.ends_with("/pixel.png"), "image url: {url}");
        Ok(PIXEL_PNG.to_vec())
    };
    let result = page.screenshot(true, None, &mut fetch).unwrap();
    assert_eq!(result.annotations.len(), 3);
    let expected = [
        ("link", "Link control", link_line),
        ("button", "Action", button_line),
        ("textbox", "Name field", input_line),
    ];
    let decoded = Pixmap::decode_png(&result.png).unwrap();
    for (index, (role, name, snapshot_line)) in expected.iter().enumerate() {
        let annotation = &result.annotations[index];
        assert_eq!(annotation.number, index as u32 + 1);
        assert_eq!(&annotation.role, role);
        assert_eq!(&annotation.name, name);
        assert_eq!(annotation.reference, parse_ref(snapshot_line));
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
        assert_eq!(badge, [211, 47, 47, 255], "badge pixel for {annotation:?}");
    }
    let plain = page.screenshot(false, None, &mut fetch).unwrap();
    assert!(plain.annotations.is_empty());
    let plain_decoded = Pixmap::decode_png(&plain.png).unwrap();
    let first = &result.annotations[0];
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
fn image_element_renders_at_its_layout_box() {
    let mut page = page_with("http://127.0.0.1:9/screenshot.html", SCREENSHOT);
    let snapshot = page.snapshot(&geometry_options()).unwrap();
    let image_line = line(&snapshot.text, "- img \"Pixel\"");
    let (x, y, width, height) = parse_box(image_line);
    assert_eq!((width, height), (64.0, 48.0));
    let mut requested = Vec::new();
    let mut fetch = |url: &str| -> Result<Vec<u8>, String> {
        requested.push(url.to_owned());
        Ok(PIXEL_PNG.to_vec())
    };
    let result = page.screenshot(false, None, &mut fetch).unwrap();
    assert_eq!(requested, vec!["http://127.0.0.1:9/pixel.png"]);
    let decoded = Pixmap::decode_png(&result.png).unwrap();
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
}
