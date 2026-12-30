use super::*;

fn recorded_events(snapshot: &str) -> Vec<String> {
    snapshot
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            let rest = trimmed.strip_prefix("- listitem \"")?;
            Some(rest.split('"').next()?.to_owned())
        })
        .collect()
}

#[test]
fn action_events_follow_user_order_and_are_trusted() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/events-order.html"));
    assert_eq!(opened.title, "Events Order");
    let text = snapshot_of(&daemon, &opened.session);
    let name = find_ref(&text, "textbox", "Name");
    let clicker = find_ref(&text, "button", "Click me");
    let color = find_ref(&text, "combobox", "Color");
    let agree = find_ref(&text, "checkbox", "Agree");
    let r1 = find_ref(&text, "radio", "First");
    let r2 = find_ref(&text, "radio", "Second");

    let result = act_ok(
        &daemon,
        &opened.session,
        json!([
            { "op": "type", "ref": name, "args": { "text": "Ada" } },
            { "op": "key", "ref": name, "args": { "key": "a", "code": "KeyA" } },
            { "op": "click", "ref": clicker },
            { "op": "select", "ref": color, "args": { "value": "blue" } },
            { "op": "check", "ref": agree },
            { "op": "click", "ref": agree },
            { "op": "click", "ref": r1 },
            { "op": "click", "ref": r2 }
        ]),
    );
    assert!(result.page_errors.is_empty(), "{:?}", result.page_errors);
    let events = recorded_events(&snapshot_of(&daemon, &opened.session));
    let expected = vec![
        "probe:probe:F",
        "name:focus:T",
        "name:focusin:T",
        "name:input:T:Ada",
        "name:change:T:Ada",
        "name:keydown:T:a",
        "name:keypress:T:a",
        "name:keyup:T:a",
        "clicker:pointerover:T",
        "clicker:pointerenter:T",
        "clicker:mouseover:T",
        "clicker:mouseenter:T",
        "clicker:pointerdown:T",
        "clicker:mousedown:T",
        "name:blur:T",
        "name:focusout:T",
        "clicker:focus:T",
        "clicker:focusin:T",
        "clicker:pointerup:T",
        "clicker:mouseup:T",
        "clicker:click:T",
        "color:input:T:blue",
        "color:change:T:blue",
        "agree:input:T:true",
        "agree:change:T:true",
        "agree:pointerover:T",
        "agree:pointerenter:T",
        "agree:mouseover:T",
        "agree:mouseenter:T",
        "agree:pointerdown:T",
        "agree:mousedown:T",
        "clicker:blur:T",
        "clicker:focusout:T",
        "agree:focus:T",
        "agree:focusin:T",
        "agree:pointerup:T",
        "agree:mouseup:T",
        "agree:click:T",
        "agree:input:T:false",
        "agree:change:T:false",
        "agree:blur:T",
        "agree:focusout:T",
        "r1:click:T",
        "r1:input:T:true",
        "r1:change:T:true",
        "r2:click:T",
        "r2-group:false:true",
        "r2:input:T:true",
        "r2:change:T:true",
    ];
    assert_eq!(events, expected);
}

#[test]
fn enter_in_text_field_submits_form_after_key_events_and_trusted_submit() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/events-order.html"));
    let text = snapshot_of(&daemon, &opened.session);
    let query = find_ref(&text, "textbox", "Query");
    act_ok(
        &daemon,
        &opened.session,
        json!([{ "op": "type", "ref": query, "args": { "text": "hi" } }]),
    );
    let result = act_ok(
        &daemon,
        &opened.session,
        json!([{ "op": "key", "ref": query, "args": { "key": "Enter", "code": "Enter" } }]),
    );
    assert_eq!(result.generation, 2);
    assert_eq!(result.title, "Events Order Result");
    assert_eq!(result.url, server.url("/events-order-result.html?q=hi"));
    assert!(result.page_errors.is_empty(), "{:?}", result.page_errors);
    let after = snapshot_of(&daemon, &opened.session);
    assert!(after.contains("- paragraph \"query=?q=hi\""), "{after}");
    let events = recorded_events(&after);
    let expected = vec![
        "probe:probe:F",
        "q:focus:T",
        "q:focusin:T",
        "q:input:T:hi",
        "q:change:T:hi",
        "q:keydown:T:Enter",
        "q:keypress:T:Enter",
        "form:submit:T",
        "q:keyup:T:Enter",
    ];
    assert_eq!(events, expected);
}
