use zotaka_core::Page;
use zotaka_protocol::SnapshotOptions;

const STYLED: &str = include_str!("../../zotaka-daemon/tests/fixtures/styled.html");
const URL: &str = "http://127.0.0.1:9/page.html";

fn page_with(html: &str) -> Page {
    let mut page = Page::new();
    page.load(URL, html.as_bytes()).unwrap();
    page
}

fn geometry_options() -> SnapshotOptions {
    SnapshotOptions {
        geometry: true,
        ..SnapshotOptions::default()
    }
}

fn property<'a>(values: &'a [(String, String)], name: &str) -> &'a str {
    values
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
        .unwrap_or_else(|| panic!("missing property {name}"))
}

#[test]
fn geometry_and_computed_style_match_the_cascade_before_snapshot() {
    let mut page = page_with(STYLED);
    let hero = page.dom().find_by_id("hero").unwrap();
    let box_ = page.layout_box(hero).expect("hero box");
    assert_eq!(
        (box_.x, box_.y, box_.width, box_.height),
        (0.0, 0.0, 300.0, 120.0)
    );
    let values = page.computed_style_properties(hero).expect("hero style");
    assert_eq!(property(&values, "color"), "rgb(51, 102, 153)");
    assert_eq!(property(&values, "font-size"), "20px");
    assert_eq!(property(&values, "display"), "block");
    assert_eq!(property(&values, "background-color"), "rgb(240, 240, 240)");
    assert_eq!(property(&values, "width"), "300px");
    assert_eq!(property(&values, "height"), "120px");
    let snapshot = page.snapshot(&geometry_options()).unwrap().text;
    let line = snapshot
        .lines()
        .find(|line| line.contains("Hero copy"))
        .expect("hero line");
    assert!(line.contains("[box=0,0 300x120]"), "{line}");
    assert!(line.contains("color=#336699"), "{line}");
}

#[test]
fn style_attribute_mutation_invalidates_and_updates_box_and_computed_width() {
    let mut page = page_with(STYLED);
    let hero = page.dom().find_by_id("hero").unwrap();
    assert_eq!(page.layout_box(hero).unwrap().width, 300.0);
    page.dom_mut()
        .set_attribute(hero, "style", "width: 220px; height: 90px");
    let updated = page.layout_box(hero).unwrap();
    assert_eq!((updated.width, updated.height), (220.0, 90.0));
    let values = page.computed_style_properties(hero).unwrap();
    assert_eq!(property(&values, "width"), "220px");
    assert_eq!(property(&values, "height"), "90px");
    let snapshot = page.snapshot(&geometry_options()).unwrap().text;
    let line = snapshot
        .lines()
        .find(|line| line.contains("Hero copy"))
        .expect("hero line");
    assert!(line.contains("[box=0,0 220x90]"), "{line}");
}

#[test]
fn dom_removal_moves_following_box_and_updates_snapshot() {
    let mut page = page_with(
        r#"<html><head><style>body { margin: 0; } p { margin: 0; width: 100px; }</style></head>
        <body><p id="a" style="height: 100px">A</p><p id="b" style="height: 20px">B</p></body></html>"#,
    );
    let body = page.dom().find_element("body").unwrap();
    let a = page.dom().find_by_id("a").unwrap();
    let b = page.dom().find_by_id("b").unwrap();
    assert_eq!(page.layout_box(b).unwrap().y, 100.0);
    assert!(page.dom_mut().remove_child(body, a));
    let moved = page.layout_box(b).unwrap();
    assert_eq!(
        (moved.x, moved.y, moved.width, moved.height),
        (0.0, 0.0, 100.0, 20.0)
    );
    let snapshot = page.snapshot(&geometry_options()).unwrap().text;
    let line = snapshot
        .lines()
        .find(|line| line.contains("\"B\""))
        .expect("B line");
    assert!(line.contains("[box=0,0 100x20]"), "{line}");
}

#[test]
fn class_change_recomputes_color_and_display_none_has_no_box() {
    let mut page = page_with(
        r#"<html><head><style>
        body { margin: 0; } p { margin: 0; width: 80px; height: 20px; color: #111111; }
        p.accent { color: #ff0000; } p.hidden { display: none; }
        </style></head>
        <body><p id="target">Target</p><p id="after">After</p></body></html>"#,
    );
    let target = page.dom().find_by_id("target").unwrap();
    let after = page.dom().find_by_id("after").unwrap();
    let values = page.computed_style_properties(target).unwrap();
    assert_eq!(property(&values, "color"), "rgb(17, 17, 17)");
    page.dom_mut().set_attribute(target, "class", "accent");
    let values = page.computed_style_properties(target).unwrap();
    assert_eq!(property(&values, "color"), "rgb(255, 0, 0)");
    assert_eq!(page.layout_box(after).unwrap().y, 20.0);
    page.dom_mut().set_attribute(target, "class", "hidden");
    assert!(page.layout_box(target).is_none());
    assert_eq!(page.layout_box(after).unwrap().y, 0.0);
    let values = page.computed_style_properties(target).unwrap();
    assert_eq!(property(&values, "display"), "none");
    assert_eq!(property(&values, "width"), "auto");
}
