use serde_json::json;
use tiny_skia::{Color, Paint, Pixmap, Rect, Transform};
use zotaka_app::frame::{FrameImage, FrameSlot, FrameUpdate};
use zotaka_app::model::{DaemonStatus, Timeline, TimelineRow, fit_rect, map_box};
use zotaka_protocol::{ScreenshotBox, SessionEvent};

fn click_event(reference: Option<&str>, ok: bool) -> SessionEvent {
    SessionEvent::Action {
        revision: 3,
        op: "click".to_owned(),
        reference: reference.map(str::to_owned),
        role: if ok {
            "button".to_owned()
        } else {
            String::new()
        },
        name: if ok {
            "Run Action".to_owned()
        } else {
            String::new()
        },
        url: "http://127.0.0.1/app.html".to_owned(),
        ok,
        status: if ok {
            "ok".to_owned()
        } else {
            "stale_ref".to_owned()
        },
        error: if ok {
            None
        } else {
            Some("stale_ref: missing".to_owned())
        },
        duration_ms: 32,
        files: Vec::new(),
    }
}

fn navigate_event() -> SessionEvent {
    SessionEvent::Action {
        revision: 4,
        op: "navigate".to_owned(),
        reference: None,
        role: "page".to_owned(),
        name: "Second Page".to_owned(),
        url: "http://127.0.0.1/next.html".to_owned(),
        ok: true,
        status: "ok".to_owned(),
        error: None,
        duration_ms: 41,
        files: Vec::new(),
    }
}

#[test]
fn daemon_status_sessions_parse_into_live_summaries() {
    let status: DaemonStatus = serde_json::from_value(json!({
        "sessions": [
            {
                "session": "s1",
                "worker_pid": 42,
                "start": "warm",
                "tabs": 1,
                "generation": 2,
                "revision": 7,
                "url": "http://127.0.0.1/app.html",
                "title": "Watch Fixture"
            },
            { "session": "s2" }
        ]
    }))
    .expect("daemon status");
    assert_eq!(status.sessions.len(), 2);
    let first = &status.sessions[0];
    assert_eq!(first.id, "s1");
    assert_eq!(first.worker_pid, Some(42));
    assert_eq!(first.url(), "http://127.0.0.1/app.html");
    assert_eq!(first.title(), "Watch Fixture");
    assert_eq!(first.generation(), 2);
    assert_eq!(first.revision(), 7);
    let second = &status.sessions[1];
    assert_eq!(second.id, "s2");
    assert_eq!(second.display_title(), "untitled");
    assert_eq!(second.url(), "");
    assert_eq!(second.generation(), 0);
    assert_eq!(second.revision(), 0);
}

#[test]
fn timeline_maps_action_events_to_rows_and_tracks_highlight_ref() {
    let events = vec![
        SessionEvent::Navigation {
            revision: 2,
            url: "http://127.0.0.1/app.html".to_owned(),
            title: "Watch Fixture".to_owned(),
            generation: 1,
        },
        click_event(Some("e1"), true),
        SessionEvent::Console {
            revision: 3,
            id: 1,
            level: zotaka_protocol::ConsoleLevel::Log,
            message: "ignored".to_owned(),
            at_ms: 5,
        },
    ];
    let mut timeline = Timeline::default();
    timeline.apply_events(&events);
    assert_eq!(timeline.rows.len(), 1);
    let row = &timeline.rows[0];
    assert_eq!(row.op, "click");
    assert_eq!(row.role, "button");
    assert_eq!(row.name, "Run Action");
    assert_eq!(row.target_label(), "button \"Run Action\"");
    assert_eq!(row.status_label(), "ok");
    assert_eq!(row.url, "http://127.0.0.1/app.html");
    assert_eq!(row.duration_ms, 32);
    assert_eq!(row.reference.as_deref(), Some("e1"));
    assert_eq!(timeline.highlight_ref.as_deref(), Some("e1"));

    timeline.apply_events(&[click_event(Some("e1"), false)]);
    assert_eq!(timeline.rows.len(), 2);
    assert_eq!(timeline.rows[1].status_label(), "stale_ref");
    assert_eq!(timeline.rows[1].target_label(), "e1");
    assert_eq!(timeline.highlight_ref, None);

    timeline.apply_events(&[click_event(Some("e2"), true)]);
    assert_eq!(timeline.highlight_ref.as_deref(), Some("e2"));
    timeline.apply_events(&[navigate_event()]);
    assert_eq!(
        timeline.rows.last().unwrap().target_label(),
        "page \"Second Page\""
    );
    assert_eq!(timeline.highlight_ref, None);

    timeline.reset();
    assert!(timeline.rows.is_empty());
    assert_eq!(timeline.highlight_ref, None);
}

#[test]
fn timeline_row_without_status_falls_back_to_ok_or_error() {
    let event: SessionEvent = serde_json::from_value(json!({
        "type": "action",
        "revision": 1,
        "op": "click",
        "ref": "e3",
        "ok": false,
        "error": "covered: blocked"
    }))
    .expect("legacy action event");
    let row = TimelineRow::from_event(&event).expect("action row");
    assert_eq!(row.status_label(), "error");
    assert_eq!(row.duration_ms, 0);
    assert!(row.role.is_empty());
    assert_eq!(row.target_label(), "e3");
}

#[test]
fn frame_slot_keeps_only_the_latest_unconsumed_frame() {
    let slot = FrameSlot::new();
    let frame = |revision: u64| FrameUpdate {
        session: "s1".to_owned(),
        revision,
        image: FrameImage {
            width: 1,
            height: 1,
            rgba: vec![revision as u8, 0, 0, 255],
        },
        highlight: None,
    };
    slot.publish(frame(1));
    slot.publish(frame(2));
    slot.publish(frame(3));
    let taken = slot.take().expect("latest frame");
    assert_eq!(taken.revision, 3);
    assert!(slot.take().is_none());
    assert!(!slot.has_frame());
    slot.publish(frame(4));
    assert!(slot.has_frame());
    slot.clear();
    assert!(slot.take().is_none());
}

#[test]
fn png_frames_decode_to_rgba_pixels() {
    let mut pixmap = Pixmap::new(4, 2).expect("pixmap");
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(34, 102, 204, 255));
    pixmap.fill_rect(
        Rect::from_xywh(0.0, 0.0, 4.0, 2.0).unwrap(),
        &paint,
        Transform::identity(),
        None,
    );
    let png = pixmap.encode_png().expect("encode png");
    let image = FrameImage::from_png(&png).expect("decode png");
    assert_eq!(image.width, 4);
    assert_eq!(image.height, 2);
    assert_eq!(image.rgba.len(), 32);
    assert_eq!(image.pixel(2, 1), Some([34, 102, 204, 255]));
    assert_eq!(image.pixel(4, 0), None);
}

#[test]
fn viewport_letterboxes_the_image_and_maps_highlight_boxes() {
    let placement = fit_rect(1000.0, 800.0, 1280, 800);
    assert!((placement.x - 0.0).abs() < 0.001);
    assert!((placement.y - 87.5).abs() < 0.001);
    assert!((placement.width - 1000.0).abs() < 0.001);
    assert!((placement.height - 625.0).abs() < 0.001);
    let mapped = map_box(
        placement,
        1280,
        800,
        ScreenshotBox {
            x: 128.0,
            y: 160.0,
            width: 320.0,
            height: 200.0,
        },
    );
    assert!((mapped.x - 100.0).abs() < 0.001);
    assert!((mapped.y - 212.5).abs() < 0.001);
    assert!((mapped.width - 250.0).abs() < 0.001);
    assert!((mapped.height - 156.25).abs() < 0.001);
    let tall = fit_rect(400.0, 600.0, 1280, 800);
    assert!((tall.width - 400.0).abs() < 0.001);
    assert!((tall.height - 250.0).abs() < 0.001);
    assert!((tall.y - 175.0).abs() < 0.001);
}
