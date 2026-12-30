use crate::support::{FixtureServer, open, snapshot, snapshot_geometry, start_daemon};

#[test]
fn styled_fixture_snapshot_has_styles_and_boxes_through_worker() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let first = open(&daemon, &server.url("/styled.html"));
    let default_snapshot = snapshot(&daemon, &first.session);
    assert_eq!(default_snapshot.title, "Styled Fixture");
    assert!(!default_snapshot.snapshot.contains("[style="));
    assert!(!default_snapshot.snapshot.contains("[box="));
    assert!(!default_snapshot.snapshot.contains("[lines="));
    assert!(default_snapshot.snapshot.contains("\"Hero copy\""));
    assert!(default_snapshot.snapshot.contains("[ref=e"));
    let first_snapshot = snapshot_geometry(&daemon, &first.session);
    let hero = first_snapshot
        .snapshot
        .lines()
        .find(|line| line.contains("\"Hero copy\""))
        .expect("hero line");
    assert!(
        hero.contains(
            "[style=color=#336699;font-size=20px;display=block;background-color=#f0f0f0]"
        ),
        "hero: {hero:?}"
    );
    assert!(hero.contains("[box=0,0 300x120]"), "hero: {hero:?}");
    let wrapped = first_snapshot
        .snapshot
        .lines()
        .find(|line| line.contains("\"Text layout has line boxes and sizes.\""))
        .expect("wrapped line");
    assert!(wrapped.contains("[lines=2]"));
    assert!(wrapped.contains("[box=0,228 200x40]"));
    let second = open(&daemon, &server.url("/styled.html"));
    let second_snapshot = snapshot_geometry(&daemon, &second.session);
    assert_eq!(first_snapshot.snapshot, second_snapshot.snapshot);
}

#[test]
fn cascade_fixture_snapshot_matches_through_worker() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/cascade.html"));
    let result = snapshot_geometry(&daemon, &opened.session);
    assert_eq!(result.title, "Cascade Fixture");
    let text = &result.snapshot;
    assert!(
        text.lines()
            .any(|line| line.contains("paragraph \"Lead\"") && line.contains("color=#333333"))
    );
    assert!(
        text.lines()
            .any(|line| line.contains("paragraph \"Inline\"") && line.contains("color=#ff00ff"))
    );
    assert!(
        text.lines()
            .any(|line| line.contains("paragraph \"Important\"") && line.contains("color=#00ff00"))
    );
    assert!(
        text.lines()
            .any(|line| line.contains("paragraph \"Inherited\"")
                && line.contains("color=#123456;font-size=18px"))
    );
    assert!(
        text.lines()
            .any(|line| line.contains("paragraph \"Custom\"")
                && line.contains("color=#aa00ff")
                && line.contains("108x20"))
    );
    let flex_a = text
        .lines()
        .find(|line| line.contains("paragraph \"A\""))
        .expect("A");
    let flex_b = text
        .lines()
        .find(|line| line.contains("paragraph \"B\""))
        .expect("B");
    assert!(flex_a.contains("100x50"));
    assert!(flex_b.contains("190x50"));
}
