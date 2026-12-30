use super::*;
use crate::support::{FixtureServer, open, snapshot_geometry, start_daemon};

#[test]
fn annotated_screenshot_labels_interactive_elements_and_maps_numbers_to_refs() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/screenshot.html"));
    let snap = snapshot_geometry(&daemon, &opened.session);
    assert!(!snap.snapshot.contains("Secret"), "{}", snap.snapshot);
    let link_line = line(&snap, "- link \"Link control\"");
    let button_line = line(&snap, "- button \"Action\"");
    let input_line = line(&snap, "- textbox \"Name field\"");
    let annotated = screenshot(&daemon, &opened.session, true);
    assert_eq!(annotated.annotations.len(), 3);
    assert!(
        annotated
            .annotations
            .iter()
            .all(|annotation| annotation.name != "Secret")
    );
    let expected = [
        ("link", "Link control", link_line),
        ("button", "Action", button_line),
        ("textbox", "Name field", input_line),
    ];
    let decoded = decode_png(&annotated);
    for (index, (role, name, snapshot_line)) in expected.iter().enumerate() {
        let annotation = &annotated.annotations[index];
        assert_eq!(annotation.number, index as u32 + 1);
        assert_eq!(&annotation.role, role);
        assert_eq!(&annotation.name, name);
        assert_eq!(annotation.reference, ref_of(snapshot_line));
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
        assert_eq!(badge, [211, 47, 47, 255], "badge for {annotation:?}");
    }
    let plain = screenshot(&daemon, &opened.session, false);
    assert!(plain.annotations.is_empty());
    let plain_decoded = decode_png(&plain);
    let first = &annotated.annotations[0];
    assert_ne!(
        pixel(
            &plain_decoded,
            first.bounds.x as u32 + 2,
            first.bounds.y as u32 + 2
        ),
        [211, 47, 47, 255]
    );
}
