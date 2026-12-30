use std::time::{Duration, Instant};

use zotaka_protocol::{ActResult, PageErrorKind};

use crate::support::{
    FixtureServer, daemon_status, navigate, open, process_alive, session_status, snapshot,
    snapshot_geometry, start_daemon, start_daemon_with_args,
};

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
        .find(|line| line.contains(&format!("paragraph \"{prefix}")))
        .unwrap_or_else(|| panic!("missing paragraph starting with {prefix} in:\n{snapshot}"));
    let start = line.find("\"").expect("quote") + 1;
    let rest = &line[start..];
    let end = rest.find('"').expect("closing quote");
    &rest[..end]
}

fn snapshot_box(line: &str) -> (f64, f64, f64, f64) {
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

#[test]
fn layout_apis_fixture_reports_real_geometry_through_protocol() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/layout.html"));
    assert_eq!(act.title, "Layout APIs Fixture");
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    let result = snapshot_geometry(&daemon, &act.session);
    assert_eq!(result.title, "Layout APIs Fixture");
    assert!(result.page_errors.is_empty(), "{:?}", result.page_errors);
    let text = &result.snapshot;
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
    assert_eq!(snapshot_box(box_line), (0.0, 0.0, 120.0, 60.0));
    let resize_line = paragraph_line(text, "Resize");
    assert_eq!(snapshot_box(resize_line), (0.0, 60.0, 220.0, 40.0));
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
    let (shift_x, shift_y, shift_width, shift_height) = snapshot_box(shift_line);
    assert_eq!((shift_x, shift_width, shift_height), (0.0, 100.0, 20.0));
    assert_eq!(shift_y.to_string(), after, "{shift_line}");
}

#[test]
fn callback_exceptions_are_typed_page_errors_without_worker_crash() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/layout-errors.html"));
    assert_eq!(act.page_errors.len(), 2, "{:?}", act.page_errors);
    for error in &act.page_errors {
        assert_eq!(error.kind, PageErrorKind::Exception);
    }
    assert!(
        act.page_errors[0].message.contains("raf boom"),
        "{:?}",
        act.page_errors[0]
    );
    assert!(
        act.page_errors[1].message.contains("resize boom"),
        "{:?}",
        act.page_errors[1]
    );
    let status = session_status(&daemon, &act.session);
    let pid = status["worker_pid"].as_i64().expect("worker pid") as i32;
    assert!(process_alive(pid));
    let result = snapshot(&daemon, &act.session);
    assert!(
        result
            .snapshot
            .contains("- heading \"Callbacks fail softly\"")
    );
    assert_eq!(result.page_errors, act.page_errors);
    assert_eq!(daemon_status(&daemon)["metrics"]["worker_crashes"], 0);
}

#[test]
fn busy_raf_callback_is_stopped_by_watchdog_and_page_stays_usable() {
    let server = FixtureServer::start();
    let (_dir, daemon) =
        start_daemon_with_args(&["--script-timeout-ms", "150", "--warm-spares", "0"]);
    let started = Instant::now();
    let act = open(&daemon, &server.url("/layout-raf-busy.html"));
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "raf callback watchdog took too long: {:?}",
        started.elapsed()
    );
    assert_eq!(act.title, "Raf Busy Fixture");
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    assert_eq!(act.page_errors[0].kind, PageErrorKind::Timeout);
    let status = session_status(&daemon, &act.session);
    let pid = status["worker_pid"].as_i64().expect("worker pid") as i32;
    assert!(process_alive(pid));
    let result = snapshot(&daemon, &act.session);
    assert!(result.snapshot.contains("- heading \"Callback survives\""));
    assert_eq!(result.page_errors, act.page_errors);
    assert_eq!(daemon_status(&daemon)["metrics"]["worker_crashes"], 0);

    let recovered = navigate(&daemon, Some(&act.session), &server.url("/js-rewrite.html"))
        .into_result::<ActResult>()
        .expect("navigate after callback timeout");
    assert_eq!(recovered.title, "After Script");
    assert!(recovered.page_errors.is_empty());
    assert_eq!(session_status(&daemon, &act.session)["worker_pid"], pid);
}

#[test]
fn busy_resize_observer_callback_is_stopped_by_watchdog() {
    let server = FixtureServer::start();
    let (_dir, daemon) =
        start_daemon_with_args(&["--script-timeout-ms", "150", "--warm-spares", "0"]);
    let started = Instant::now();
    let act = open(&daemon, &server.url("/layout-resize-busy.html"));
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "resize observer watchdog took too long: {:?}",
        started.elapsed()
    );
    assert_eq!(act.title, "Resize Busy Fixture");
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    assert_eq!(act.page_errors[0].kind, PageErrorKind::Timeout);
    let status = session_status(&daemon, &act.session);
    let pid = status["worker_pid"].as_i64().expect("worker pid") as i32;
    assert!(process_alive(pid));
    let result = snapshot(&daemon, &act.session);
    assert!(result.snapshot.contains("- heading \"Observer survives\""));
    assert_eq!(result.page_errors, act.page_errors);
    assert_eq!(daemon_status(&daemon)["metrics"]["worker_crashes"], 0);
}

#[test]
fn heap_exhaustion_in_raf_callback_returns_heap_limit_and_worker_stays_alive() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon_with_args(&[
        "--js-heap-max-bytes",
        "16777216",
        "--script-timeout-ms",
        "5000",
        "--warm-spares",
        "0",
    ]);
    let started = Instant::now();
    let act = open(&daemon, &server.url("/layout-heap.html"));
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "callback heap cap took too long: {:?}",
        started.elapsed()
    );
    assert_eq!(act.title, "Layout Heap Fixture");
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    assert_eq!(act.page_errors[0].kind, PageErrorKind::HeapLimit);
    let status = session_status(&daemon, &act.session);
    let pid = status["worker_pid"].as_i64().expect("worker pid") as i32;
    assert!(process_alive(pid));
    assert_eq!(daemon_status(&daemon)["metrics"]["worker_crashes"], 0);
    let result = snapshot(&daemon, &act.session);
    assert!(
        result
            .snapshot
            .contains("- heading \"Heap callback survives\"")
    );
    assert_eq!(result.page_errors, act.page_errors);

    let recovered = navigate(&daemon, Some(&act.session), &server.url("/js-rewrite.html"))
        .into_result::<ActResult>()
        .expect("navigate after callback heap limit");
    assert_eq!(recovered.title, "After Script");
    assert!(recovered.page_errors.is_empty());
    assert_eq!(session_status(&daemon, &act.session)["worker_pid"], pid);
}
