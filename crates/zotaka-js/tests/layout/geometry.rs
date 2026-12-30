use zotaka_js::ScriptSettings;
use zotaka_protocol::SnapshotOptions;

use crate::support::{paragraph_line, paragraph_text, runtime_with};

const LAYOUT: &str = include_str!("../../../zotaka-daemon/tests/fixtures/layout.html");

#[test]
fn layout_apis_fixture_reports_geometry_observers_raf_and_media() {
    let mut runtime = runtime_with(LAYOUT, ScriptSettings::default());
    let snapshot = runtime
        .snapshot(&SnapshotOptions {
            geometry: true,
            ..SnapshotOptions::default()
        })
        .expect("snapshot");
    assert!(
        snapshot.page_errors.is_empty(),
        "{:?}",
        snapshot.page_errors
    );
    let text = &snapshot.text;
    assert_eq!(
        paragraph_text(text, "rect="),
        "rect=0,0,120,60|offset=120x60|client=120x60|prop=20px"
    );
    assert_eq!(
        paragraph_text(text, "computed="),
        "computed=rgb(51, 102, 153);20px;block;rgb(240, 240, 240);120px;60px"
    );
    assert_eq!(
        paragraph_text(text, "media="),
        "media=true,false,true,true,true,true"
    );
    assert_eq!(
        paragraph_text(text, "viewport="),
        "viewport=1280x800:1280x800"
    );
    assert_eq!(paragraph_text(text, "resize="), "resize=120x40,220x40");
    assert_eq!(paragraph_text(text, "intersect="), "intersect=out,in");
    assert_eq!(paragraph_text(text, "raf="), "raf=fired");
    let box_line = paragraph_line(text, "Box");
    assert!(
        box_line.contains("color=#336699;font-size=20px;display=block;background-color=#f0f0f0")
    );
    assert!(box_line.contains("[box=0,0 120x60]"), "{box_line}");
    let resize_line = paragraph_line(text, "Resize");
    assert!(resize_line.contains("[box=0,60 220x40]"), "{resize_line}");
    let relayout = paragraph_text(text, "relayout=");
    let (transition, resize_rect) = relayout.split_once("|").expect("relayout parts");
    let (before, after) = transition
        .strip_prefix("relayout=")
        .expect("relayout prefix")
        .split_once("->")
        .expect("relayout arrow");
    assert_ne!(before, after, "{relayout}");
    assert_eq!(resize_rect, "resizeRect=220");
    let shift_line = paragraph_line(text, "Shift");
    let marker = "[box=0,";
    let start = shift_line.find(marker).expect("shift box") + marker.len();
    let rest = &shift_line[start..];
    let y_end = rest.find(' ').expect("shift y end");
    let shift_y = &rest[..y_end];
    assert_eq!(
        shift_y, after,
        "relayout should match snapshot: {shift_line}"
    );
    assert!(shift_line.contains("100x20]"), "{shift_line}");
    assert!(snapshot.text.contains("title: Layout APIs Fixture"));
}

#[test]
fn bounding_rect_edges_and_offset_properties_are_consistent() {
    let html = r#"<html><head><title>Rect</title><style>
      body { margin: 0; } p { margin: 0; }
      #first { width: 100px; height: 30px; } #second { width: 40px; height: 10px; }
    </style></head><body><p id="first">First</p><p id="second">Second</p>
    <p id="out">pending</p><script>
      const rect = document.getElementById("second").getBoundingClientRect();
      const second = document.getElementById("second");
      document.getElementById("out").textContent = "edges=" + [rect.left, rect.top, rect.right, rect.bottom, second.offsetLeft, second.offsetTop, second.getClientRects().length].join(",");
    </script></body></html>"#;
    let mut runtime = runtime_with(html, ScriptSettings::default());
    let snapshot = runtime
        .snapshot(&SnapshotOptions {
            geometry: true,
            ..SnapshotOptions::default()
        })
        .expect("snapshot");
    assert!(
        snapshot.page_errors.is_empty(),
        "{:?}",
        snapshot.page_errors
    );
    assert_eq!(
        paragraph_text(&snapshot.text, "edges="),
        "edges=0,30,40,40,0,30,1"
    );
}

#[test]
fn append_remove_and_text_mutations_update_rect_and_snapshot() {
    let html = r#"<html><head><title>Mutate</title><style>
      body { margin: 0; } p { margin: 0; width: 100px; }
      #below { height: 20px; } #grow { width: 100px; }
    </style></head><body><div id="grow"></div><p id="below">Below</p>
    <p id="out">start</p><script>
      const out = document.getElementById("out");
      const below = document.getElementById("below");
      const grow = document.getElementById("grow");
      const start = below.getBoundingClientRect().y;
      const extra = document.createElement("p");
      extra.style.height = "30px";
      grow.appendChild(extra);
      const added = below.getBoundingClientRect().y;
      grow.removeChild(extra);
      const removed = below.getBoundingClientRect().y;
      grow.textContent = "Taller text";
      const texted = below.getBoundingClientRect().y;
      out.textContent = "values=" + [start, added, removed, texted].join(",");
    </script></body></html>"#;
    let mut runtime = runtime_with(html, ScriptSettings::default());
    let snapshot = runtime
        .snapshot(&SnapshotOptions {
            geometry: true,
            ..SnapshotOptions::default()
        })
        .expect("snapshot");
    assert!(
        snapshot.page_errors.is_empty(),
        "{:?}",
        snapshot.page_errors
    );
    let output = paragraph_text(&snapshot.text, "values=");
    let numbers: Vec<f64> = output
        .strip_prefix("values=")
        .expect("values prefix")
        .split(',')
        .map(|part| part.parse::<f64>().expect("number"))
        .collect();
    assert_eq!(numbers.len(), 4);
    assert_eq!(numbers[0], 0.0);
    assert_eq!(numbers[1], 30.0);
    assert_eq!(numbers[2], 0.0);
    assert!(numbers[3] > 0.0, "{numbers:?}");
    let below_line = paragraph_line(&snapshot.text, "Below");
    let expected = format!("[box=0,{} 100x20]", numbers[3]);
    assert!(below_line.contains(&expected), "{below_line} vs {expected}");
}
