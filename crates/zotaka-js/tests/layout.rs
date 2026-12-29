use std::sync::Arc;

use zotaka_core::Page;
use zotaka_js::{NoWatchdog, PageRuntime, ScriptSettings, init_v8};
use zotaka_protocol::{PageErrorKind, SnapshotOptions};

const URL: &str = "http://127.0.0.1:9/page.html";
const LAYOUT: &str = include_str!("../../zotaka-daemon/tests/fixtures/layout.html");
const LAYOUT_ERRORS: &str = include_str!("../../zotaka-daemon/tests/fixtures/layout-errors.html");
const LAYOUT_HEAP: &str = include_str!("../../zotaka-daemon/tests/fixtures/layout-heap.html");

fn no_fetch(_: &str) -> Result<zotaka_js::FetchedResource, String> {
    Err("no fetch in test".to_owned())
}

fn runtime_with(html: &str, settings: ScriptSettings) -> PageRuntime {
    init_v8();
    let mut runtime = PageRuntime::new(Page::new(), Arc::new(NoWatchdog));
    runtime.prepare().expect("isolate");
    runtime
        .load_and_run(URL, html.as_bytes(), settings, &mut no_fetch)
        .expect("navigate");
    runtime
}

fn paragraph_line<'a>(snapshot: &'a str, name: &str) -> &'a str {
    let needle = format!("paragraph \"{name}\"");
    snapshot
        .lines()
        .find(|line| line.contains(&needle))
        .unwrap_or_else(|| panic!("missing {needle} in:\n{snapshot}"))
}

fn paragraph_text<'a>(snapshot: &'a str, prefix: &str) -> &'a str {
    let line = snapshot
        .lines()
        .find(|line| line.contains(prefix))
        .unwrap_or_else(|| panic!("missing line containing {prefix} in:\n{snapshot}"));
    let start = line.find("\"").expect("quote") + 1;
    let rest = &line[start..];
    let end = rest.find('"').expect("closing quote");
    &rest[..end]
}

#[test]
fn layout_apis_fixture_reports_geometry_observers_raf_and_media() {
    let mut runtime = runtime_with(LAYOUT, ScriptSettings::default());
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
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
fn observer_and_raf_callback_exceptions_are_typed_page_errors() {
    let mut runtime = runtime_with(LAYOUT_ERRORS, ScriptSettings::default());
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(snapshot.page_errors.len(), 2, "{:?}", snapshot.page_errors);
    assert!(
        snapshot
            .page_errors
            .iter()
            .all(|error| error.kind == PageErrorKind::Exception)
    );
    assert!(
        snapshot.page_errors[0].message.contains("raf boom"),
        "{:?}",
        snapshot.page_errors
    );
    assert!(
        snapshot.page_errors[1].message.contains("resize boom"),
        "{:?}",
        snapshot.page_errors
    );
    assert!(snapshot.text.contains("heading \"Callbacks fail softly\""));
}

#[test]
fn heap_exhaustion_in_raf_callback_is_heap_limit_and_page_survives() {
    let settings = ScriptSettings {
        timeout_ms: 5_000,
        heap_max_bytes: 16 * 1024 * 1024,
    };
    let mut runtime = runtime_with(LAYOUT_HEAP, settings);
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(snapshot.page_errors.len(), 1, "{:?}", snapshot.page_errors);
    assert_eq!(snapshot.page_errors[0].kind, PageErrorKind::HeapLimit);
    assert!(snapshot.text.contains("heading \"Heap callback survives\""));
}

#[test]
fn unobserve_disconnect_and_cancel_raf_prevent_callbacks() {
    let html = r#"<html><head><title>Cancel</title><style>
      body { margin: 0; } p { margin: 0; width: 50px; height: 20px; }
    </style></head><body><p id="target">Target</p><p id="out">clean</p>
    <script>
      const out = document.getElementById("out");
      const target = document.getElementById("target");
      const resizeObserver = new ResizeObserver(function () {
        out.textContent = "resize-fired";
      });
      resizeObserver.observe(target);
      resizeObserver.unobserve(target);
      const intersectionObserver = new IntersectionObserver(function () {
        out.textContent = "intersect-fired";
      });
      intersectionObserver.observe(target);
      intersectionObserver.disconnect();
      const frame = requestAnimationFrame(function () {
        out.textContent = "raf-fired";
      });
      cancelAnimationFrame(frame);
      target.style.width = "80px";
    </script></body></html>"#;
    let mut runtime = runtime_with(html, ScriptSettings::default());
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert!(
        snapshot.page_errors.is_empty(),
        "{:?}",
        snapshot.page_errors
    );
    let out_line = paragraph_line(&snapshot.text, "clean");
    assert!(out_line.contains("paragraph \"clean\""), "{out_line}");
    let target_line = paragraph_line(&snapshot.text, "Target");
    assert!(target_line.contains("[box=0,0 80x20]"), "{target_line}");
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
        .snapshot(&SnapshotOptions::default())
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
        .snapshot(&SnapshotOptions::default())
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
