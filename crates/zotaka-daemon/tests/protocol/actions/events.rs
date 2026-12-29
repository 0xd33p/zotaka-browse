use super::*;

#[test]
fn click_type_select_check_hover_scroll_key_and_submit_events_run_with_bubbling() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/actions-events.html"));
    assert_eq!(opened.title, "Actions Events");
    let text = snapshot_of(&daemon, &opened.session);
    let link = find_ref(&text, "link", "Next page");
    let name = find_ref(&text, "textbox", "Name");
    let colors = find_ref(&text, "combobox", "Color");
    let agree = find_ref(&text, "checkbox", "Agree");
    let hover_target = find_ref(&text, "button", "Hover me");
    let scroller = find_ref(&text, "paragraph", "scroller");
    let outside = find_ref(&text, "paragraph", "outside");
    let submit = find_ref(&text, "button", "Prevent");

    let result = act_ok(
        &daemon,
        &opened.session,
        json!([
            { "op": "type", "ref": name, "args": { "text": "Ada" } },
            { "op": "key", "args": { "key": "Escape", "code": "Escape" } },
            { "op": "key", "args": { "key": "a", "code": "KeyA" } },
            { "op": "select", "ref": colors, "args": { "value": "blue" } },
            { "op": "check", "ref": agree },
            { "op": "click", "ref": agree },
            { "op": "hover", "ref": hover_target },
            { "op": "hover", "ref": outside },
            { "op": "scroll", "args": { "x": 10, "y": 120 } },
            { "op": "scroll", "ref": scroller, "args": { "x": 5, "y": 30 } },
            { "op": "click", "ref": hover_target },
            { "op": "click", "ref": submit }
        ]),
    );
    assert!(result.page_errors.is_empty(), "{:?}", result.page_errors);
    assert_eq!(result.generation, 1);
    assert_eq!(result.url, server.url("/actions-events.html"));
    assert_eq!(result.title, "Actions Events");
    let after = snapshot_of(&daemon, &opened.session);
    let events: Vec<String> = after
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            let rest = trimmed.strip_prefix("- listitem \"")?;
            Some(rest.split('"').next()?.to_owned())
        })
        .collect();
    for expected in [
        "input:Ada",
        "change:Ada",
        "keydown:Escape",
        "keyup:Escape",
        "keydown:a",
        "keypress:a",
        "keyup:a",
        "select:blue",
        "check:true",
        "agree-click",
        "check:false",
        "over",
        "enter",
        "move",
        "out",
        "scroll:10x120",
        "scroller:5x30",
        "clicked",
        "bubbled:hover-target",
        "bubbled:submit-prevent",
        "submit-prevented",
    ] {
        assert!(
            events.iter().any(|event| event == expected),
            "missing {expected} in {events:?}"
        );
    }
    assert!(
        !events.iter().any(|event| event == "keypress:Escape"),
        "preventDefault should stop keypress: {events:?}"
    );
    assert!(after.contains("paragraph \"prevented\""), "{after}");
    assert!(
        result
            .delta
            .added
            .iter()
            .any(|line| line.contains("listitem \"submit-prevented\"")),
        "{:?}",
        result.delta
    );
    assert!(
        result
            .delta
            .changed
            .iter()
            .any(|change| change.after.contains("paragraph \"prevented\"")),
        "{:?}",
        result.delta
    );

    let link_click = act_ok(
        &daemon,
        &opened.session,
        json!([{ "op": "click", "ref": link }]),
    );
    assert_eq!(link_click.generation, 2);
    assert_eq!(link_click.url, server.url("/fixture.html"));
    assert_eq!(link_click.title, "Zotaka Fixture");
}

#[test]
fn action_handler_errors_and_rejections_become_typed_page_errors() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/actions-events.html"));
    let text = snapshot_of(&daemon, &opened.session);
    let throw_button = find_ref(&text, "button", "Throw");
    let reject_button = find_ref(&text, "button", "Reject");
    let result = act_ok(
        &daemon,
        &opened.session,
        json!([
            { "op": "click", "ref": throw_button },
            { "op": "click", "ref": reject_button }
        ]),
    );
    assert_eq!(result.page_errors.len(), 2, "{:?}", result.page_errors);
    for error in &result.page_errors {
        assert_eq!(error.kind, zotaka_protocol::PageErrorKind::Exception);
    }
    assert!(
        result
            .page_errors
            .iter()
            .any(|error| error.message.contains("action boom")),
        "{:?}",
        result.page_errors
    );
    assert!(
        result
            .page_errors
            .iter()
            .any(|error| error.message.contains("reject boom")),
        "{:?}",
        result.page_errors
    );
    let snapshot_result = snapshot(&daemon, &opened.session);
    assert_eq!(snapshot_result.page_errors.len(), 2);
}
