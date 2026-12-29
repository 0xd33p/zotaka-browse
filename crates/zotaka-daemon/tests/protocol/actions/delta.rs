use super::*;

#[test]
fn delta_lists_added_removed_and_changed_nodes_without_repeating_unchanged_lines() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/actions-delta.html"));
    let baseline = snapshot(&daemon, &opened.session);
    let text = &baseline.snapshot;
    let status = find_ref(text, "paragraph", "Before");
    let gone = find_ref(text, "listitem", "Gone");
    let add = find_ref(text, "button", "Add item");
    let remove = find_ref(text, "button", "Remove item");
    let change = find_ref(text, "button", "Change status");

    let result = act_ok(
        &daemon,
        &opened.session,
        json!([
            { "op": "click", "ref": add },
            { "op": "click", "ref": remove },
            { "op": "click", "ref": change }
        ]),
    );
    let delta: &Delta = &result.delta;
    assert_eq!(delta.revision, result.revision);
    assert_eq!(delta.previous_revision, Some(baseline.revision));
    assert!(result.revision > baseline.revision);
    assert!(!delta.truncated);
    assert_eq!(delta.added.len(), 1, "{:?}", delta.added);
    assert!(
        delta.added[0].contains("listitem \"Added\""),
        "{:?}",
        delta.added
    );
    assert_eq!(delta.removed.len(), 1, "{:?}", delta.removed);
    assert!(
        delta.removed[0].contains("listitem \"Gone\""),
        "{:?}",
        delta.removed
    );
    assert_eq!(delta.changed.len(), 1, "{:?}", delta.changed);
    let status_change = &delta.changed[0];
    assert_eq!(status_change.reference, status);
    assert!(status_change.before.contains("paragraph \"Before\""));
    assert!(status_change.after.contains("paragraph \"After\""));
    for entry in delta
        .added
        .iter()
        .chain(delta.removed.iter())
        .chain(delta.changed.iter().map(|change| &change.after))
    {
        assert!(!entry.contains("Keep"), "unchanged line repeated: {entry}");
        assert!(
            !entry.contains("heading \"Delta\""),
            "unchanged line repeated: {entry}"
        );
        assert!(
            !entry.contains("Add item"),
            "unchanged line repeated: {entry}"
        );
        assert!(
            !entry.contains("Remove item"),
            "unchanged line repeated: {entry}"
        );
        assert!(
            !entry.contains("Change status"),
            "unchanged line repeated: {entry}"
        );
        assert_ne!(gone, status);
    }
    let after = snapshot_of(&daemon, &opened.session);
    assert!(after.contains("- listitem \"Added\""));
    assert!(!after.contains("- listitem \"Gone\""));
    assert!(after.contains("- paragraph \"After\""));

    let hover_result = act_ok(
        &daemon,
        &opened.session,
        json!([{ "op": "hover", "ref": add }]),
    );
    assert_eq!(hover_result.revision, result.revision + 1);
    assert_eq!(hover_result.delta.previous_revision, Some(result.revision));
    assert!(hover_result.delta.added.is_empty());
    assert!(hover_result.delta.removed.is_empty());
    assert!(hover_result.delta.changed.is_empty());
}
