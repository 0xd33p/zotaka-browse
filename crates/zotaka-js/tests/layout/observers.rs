use zotaka_js::ScriptSettings;
use zotaka_protocol::{PageErrorKind, SnapshotOptions};

use crate::support::{paragraph_line, paragraph_text, runtime_with};

const LAYOUT_ERRORS: &str =
    include_str!("../../../zotaka-daemon/tests/fixtures/layout-errors.html");
const LAYOUT_HEAP: &str = include_str!("../../../zotaka-daemon/tests/fixtures/layout-heap.html");

#[test]
fn observer_and_raf_callback_exceptions_are_typed_page_errors() {
    let mut runtime = runtime_with(LAYOUT_ERRORS, ScriptSettings::default());
    let snapshot = runtime
        .snapshot(&SnapshotOptions {
            geometry: true,
            ..SnapshotOptions::default()
        })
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
        .snapshot(&SnapshotOptions {
            geometry: true,
            ..SnapshotOptions::default()
        })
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
    assert_eq!(paragraph_text(&snapshot.text, "clean"), "clean");
    let target_line = paragraph_line(&snapshot.text, "Target");
    assert!(target_line.contains("[box=0,0 80x20]"), "{target_line}");
}

#[test]
fn resize_observer_fires_on_dom_driven_size_change() {
    let html = r#"<html><head><title>Resize</title><style>
      body { margin: 0; } p { margin: 0; } #target { width: 100px; }
    </style></head><body><div id="target"></div><p id="out">pending</p>
    <script>
      var resizeLog = [];
      var resizeObserver = new ResizeObserver(function (entries) {
        for (const entry of entries) {
          resizeLog.push(entry.contentRect.width + "x" + entry.contentRect.height);
        }
        document.getElementById("out").textContent = "resize=" + resizeLog.join(",");
      });
      resizeObserver.observe(document.getElementById("target"));
    </script>
    <script>
      var added = document.createElement("p");
      added.style.height = "50px";
      document.getElementById("target").appendChild(added);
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
        paragraph_text(&snapshot.text, "resize="),
        "resize=100x0,100x50"
    );
}

#[test]
fn intersection_observer_reports_enter_then_leave() {
    let html = r#"<html><head><title>Intersect</title><style>
      body { margin: 0; } p { margin: 0; }
      #spacer { height: 900px; } #mover { width: 100px; height: 30px; }
    </style></head><body><p id="spacer">Spacer</p><p id="mover">Mover</p>
    <p id="out">pending</p>
    <script>
      var intersectionLog = [];
      var intersectionObserver = new IntersectionObserver(function (entries) {
        for (const entry of entries) {
          intersectionLog.push(entry.isIntersecting ? "in" : "out");
        }
        document.getElementById("out").textContent = "intersect=" + intersectionLog.join(",");
      });
      intersectionObserver.observe(document.getElementById("mover"));
    </script>
    <script>
      document.getElementById("spacer").style.height = "100px";
    </script>
    <script>
      document.getElementById("spacer").style.height = "900px";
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
        paragraph_text(&snapshot.text, "intersect="),
        "intersect=out,in,out"
    );
}
