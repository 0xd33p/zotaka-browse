use zotaka_core::Page;
use zotaka_protocol::SnapshotOptions;

const STYLED: &str = include_str!("../../zotaka-daemon/tests/fixtures/styled.html");
const CASCADE: &str = include_str!("../../zotaka-daemon/tests/fixtures/cascade.html");
const URL: &str = "http://127.0.0.1:9/styled.html";

#[derive(Debug, Clone, Copy, PartialEq)]
struct Box {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

fn geometry_options() -> SnapshotOptions {
    SnapshotOptions {
        geometry: true,
        ..SnapshotOptions::default()
    }
}

fn snapshot_of(html: &str) -> String {
    let mut page = Page::new();
    page.load(URL, html.as_bytes()).unwrap();
    page.snapshot(&geometry_options()).unwrap().text
}

fn line_with<'a>(snapshot: &'a str, label: &str) -> &'a str {
    let needle = format!("\"{label}\"");
    snapshot
        .lines()
        .find(|line| line.contains(&needle))
        .unwrap_or_else(|| panic!("missing line with {needle} in:\n{snapshot}"))
}

fn box_of(snapshot: &str, label: &str) -> Box {
    let line = line_with(snapshot, label);
    let start = line.find("[box=").expect("box attribute") + 5;
    let rest = &line[start..];
    let end = rest.find(']').expect("box end");
    let inner = &rest[..end];
    let (position, size) = inner.split_once(' ').expect("box parts");
    let (x, y) = position.split_once(',').expect("box position");
    let (width, height) = size.split_once('x').expect("box size");
    Box {
        x: x.parse().unwrap(),
        y: y.parse().unwrap(),
        width: width.parse().unwrap(),
        height: height.parse().unwrap(),
    }
}

#[test]
fn styled_fixture_snapshot_shows_computed_style_and_box() {
    let snapshot = snapshot_of(STYLED);
    let hero = line_with(&snapshot, "Hero copy");
    assert!(
        hero.contains(
            "[style=color=#336699;font-size=20px;display=block;background-color=#f0f0f0]"
        ),
        "hero line: {hero}"
    );
    assert!(hero.contains("[box=0,0 300x120]"), "hero line: {hero}");
    assert_eq!(
        box_of(&snapshot, "Hero copy"),
        Box {
            x: 0.0,
            y: 0.0,
            width: 300.0,
            height: 120.0,
        }
    );
    assert!(
        snapshot
            .lines()
            .filter(|line| line.contains("[style=") && line.contains("[box="))
            .count()
            >= 9
    );
}

#[test]
fn cascade_fixture_matches_specificity_inheritance_custom_properties_flex_and_grid() {
    let snapshot = snapshot_of(CASCADE);
    assert!(line_with(&snapshot, "Lead").contains("color=#333333;font-size=16px"));
    assert!(line_with(&snapshot, "Inline").contains("color=#ff00ff;font-size=16px"));
    assert!(line_with(&snapshot, "Important").contains("color=#00ff00;font-size=16px"));
    assert!(line_with(&snapshot, "Order").contains("color=#666666;font-size=16px"));
    assert!(line_with(&snapshot, "Fallback").contains("color=#00aa00;font-size=16px"));
    assert!(
        line_with(&snapshot, "Inherited").contains("color=#123456;font-size=18px"),
        "inherited line: {}",
        line_with(&snapshot, "Inherited")
    );
    let custom = line_with(&snapshot, "Custom");
    assert!(custom.contains("color=#aa00ff;font-size=16px"));
    assert_eq!(
        box_of(&snapshot, "Custom"),
        Box {
            x: 0.0,
            y: 116.0,
            width: 108.0,
            height: 20.0,
        }
    );
    let flex = box_of(&snapshot, "Flex");
    let flex_a = box_of(&snapshot, "A");
    let flex_b = box_of(&snapshot, "B");
    assert_eq!((flex.width, flex.height), (300.0, 50.0));
    assert_eq!((flex_a.width, flex_a.height), (100.0, 50.0));
    assert_eq!((flex_b.width, flex_b.height), (190.0, 50.0));
    assert_eq!(flex_b.x - flex_a.x, 110.0);
    assert_eq!(flex_a.y, flex.y);
    let grid = box_of(&snapshot, "Grid");
    let grid_a = box_of(&snapshot, "GA");
    let grid_b = box_of(&snapshot, "GB");
    assert_eq!((grid.width, grid.height), (300.0, 30.0));
    assert_eq!((grid_a.width, grid_a.height), (100.0, 30.0));
    assert_eq!((grid_b.width, grid_b.height), (190.0, 30.0));
    assert_eq!(grid_b.x - grid_a.x, 110.0);
    assert_eq!(grid_a.y, grid.y);
}

#[test]
fn text_layout_produces_line_boxes_and_sizes() {
    let snapshot = snapshot_of(STYLED);
    let line = line_with(&snapshot, "Text layout has line boxes and sizes.");
    assert!(line.contains("[box=0,228 200x40]"), "wrapped line: {line}");
    assert!(line.contains("[lines=2]"), "wrapped line: {line}");
    assert!(line.contains("[text=154.7x40]"), "wrapped line: {line}");
    assert!(
        line.contains("[line-sizes=159.78x20;131.33x20]"),
        "wrapped line: {line}"
    );
}

#[test]
fn snapshots_and_boxes_are_stable_across_runs() {
    let first = snapshot_of(STYLED);
    let second = snapshot_of(STYLED);
    assert_eq!(first, second);
    let mut page = Page::new();
    page.load(URL, STYLED.as_bytes()).unwrap();
    let repeated = page.snapshot(&geometry_options()).unwrap().text;
    let again = page.snapshot(&geometry_options()).unwrap().text;
    assert_eq!(first, repeated);
    assert_eq!(repeated, again);
}
