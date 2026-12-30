use super::*;

#[test]
fn form_batch_fills_checks_selects_and_submits_returning_delta_and_state() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/actions-form.html"));
    assert_eq!(opened.title, "Actions Form");
    assert_eq!(opened.generation, 1);
    assert_eq!(opened.revision, 1);
    assert_eq!(opened.delta.previous_revision, None);
    assert!(
        opened
            .delta
            .added
            .iter()
            .any(|line| line.contains("heading \"Settings Form\"")),
        "{:?}",
        opened.delta
    );
    let text = snapshot_of(&daemon, &opened.session);
    let first = find_ref(&text, "textbox", "First name");
    let email = find_ref(&text, "textbox", "Email");
    let plan = find_ref(&text, "combobox", "Plan");
    let tags = find_ref(&text, "combobox", "Tags");
    let newsletter = find_ref(&text, "checkbox", "Newsletter");
    let save = find_ref(&text, "button", "Save");
    let before = snapshot(&daemon, &opened.session);
    assert_eq!(before.revision, 1);

    let result = act_ok(
        &daemon,
        &opened.session,
        json!([
            { "op": "type", "ref": first, "args": { "text": "Ada" } },
            { "op": "type", "ref": email, "args": { "text": "ada@example.com" } },
            { "op": "select", "ref": plan, "args": { "value": "pro" } },
            { "op": "select", "ref": tags, "args": { "values": ["one", "two"] } },
            { "op": "check", "ref": newsletter },
            { "op": "click", "ref": save }
        ]),
    );
    assert_eq!(result.session, opened.session);
    assert_eq!(result.title, "Actions Result");
    assert_eq!(result.generation, 2);
    assert!(result.settled, "result should be settled");
    assert!(
        result.pending_requests.is_empty(),
        "{:?}",
        result.pending_requests
    );
    assert!(result.page_errors.is_empty(), "{:?}", result.page_errors);
    assert_eq!(result.revision, 2);
    assert_eq!(result.delta.revision, 2);
    assert_eq!(result.delta.previous_revision, Some(1));
    for expected in [
        "/actions-result?",
        "first=Ada",
        "email=ada%40example.com",
        "plan=pro",
        "tags=one&tags=two",
        "newsletter=on",
        "token=secret",
        "save=1",
    ] {
        assert!(result.url.contains(expected), "url: {}", result.url);
    }
    assert!(!result.url.contains("ignored"), "url: {}", result.url);
    assert!(
        result
            .delta
            .added
            .iter()
            .any(|line| line.contains("heading \"Submitted\"")),
        "{:?}",
        result.delta
    );
    for expected in [
        "first=Ada",
        "email=ada@example.com",
        "plan=pro",
        "newsletter=on",
    ] {
        assert!(
            result
                .delta
                .added
                .iter()
                .any(|line| line.contains(expected)),
            "missing {expected} in delta {:?}",
            result.delta
        );
    }
    assert!(
        !result
            .delta
            .added
            .iter()
            .any(|line| line.contains("Settings Form")),
        "navigation delta should not repeat old page: {:?}",
        result.delta
    );
    let after = snapshot(&daemon, &opened.session);
    assert_eq!(after.url, result.url);
    assert_eq!(after.title, "Actions Result");
    assert_eq!(after.generation, 2);
    assert_eq!(after.revision, 2);
    assert!(after.snapshot.contains("- paragraph \"first=Ada\""));
    assert!(after.snapshot.contains("- paragraph \"newsletter=on\""));
}

#[test]
fn post_form_submits_urlencoded_body_with_hidden_and_submitter_fields() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/actions-post.html"));
    let text = snapshot_of(&daemon, &opened.session);
    let note = find_ref(&text, "textbox", "Note");
    let send = find_ref(&text, "button", "Send");
    let result = act_ok(
        &daemon,
        &opened.session,
        json!([
            { "op": "type", "ref": note, "args": { "text": "Hello world" } },
            { "op": "click", "ref": send }
        ]),
    );
    assert_eq!(result.title, "Actions Result");
    assert_eq!(result.url, server.url("/actions-result"));
    assert_eq!(result.generation, 2);
    assert!(result.page_errors.is_empty(), "{:?}", result.page_errors);
    let after = snapshot(&daemon, &opened.session);
    for expected in [
        "- paragraph \"note=Hello world\"",
        "- paragraph \"token=secret\"",
        "- paragraph \"send=send-1\"",
    ] {
        assert!(
            after.snapshot.contains(expected),
            "missing {expected} in snapshot:\n{}",
            after.snapshot
        );
    }
    assert!(
        !after.snapshot.contains("ignored="),
        "disabled control was submitted:\n{}",
        after.snapshot
    );
}
