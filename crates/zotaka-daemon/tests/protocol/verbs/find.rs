use serde_json::json;
use zotaka_protocol::{ErrorCode, FindResult, verbs};

use super::{find, send};
use crate::support::{FixtureServer, error_of, open, start_daemon};

#[test]
fn find_returns_matching_nodes_with_context() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/find.html"));

    let found: FindResult = find(&daemon, &opened.session, json!({ "query": "Save" }))
        .into_result()
        .expect("find result");
    assert_eq!(found.session, opened.session);
    assert_eq!(found.url, server.url("/find.html"));
    assert_eq!(found.title, "Find Fixture");
    assert_eq!(found.revision, opened.revision);
    assert!(!found.truncated);
    assert_eq!(found.matches.len(), 1, "{:?}", found.matches);
    let save = &found.matches[0];
    assert!(save.reference.starts_with('e'), "{}", save.reference);
    assert_eq!(save.role, "button");
    assert_eq!(save.name, "Save changes");
    assert!(
        save.line.contains("- button \"Save changes\""),
        "{}",
        save.line
    );
    assert!(save.line.contains(&format!("[ref={}]", save.reference)));
    assert!(
        save.context.iter().any(
            |line| line.trim() == "- heading \"Settings\" [level=2] [ref=e4]"
                || line.contains("heading \"Settings\"")
        ),
        "context: {:?}",
        save.context
    );

    let items: FindResult = find(
        &daemon,
        &opened.session,
        json!({ "query": "item", "role": "listitem" }),
    )
    .into_result()
    .expect("find listitems");
    let names: Vec<&str> = items
        .matches
        .iter()
        .map(|item| item.name.as_str())
        .collect();
    assert_eq!(names, vec!["Item Alpha", "Item Beta"]);
    for item in &items.matches {
        assert_eq!(item.role, "listitem");
        assert!(item.reference.starts_with('e'));
        assert!(!item.context.is_empty());
    }

    let limited: FindResult = find(
        &daemon,
        &opened.session,
        json!({ "role": "listitem", "max": 1, "context": 1 }),
    )
    .into_result()
    .expect("find limited");
    assert_eq!(limited.matches.len(), 1);
    assert!(limited.truncated);
    assert!(limited.matches[0].context.len() <= 2);

    let none: FindResult = find(&daemon, &opened.session, json!({ "query": "missing" }))
        .into_result()
        .expect("find missing");
    assert!(none.matches.is_empty());
    assert!(!none.truncated);
}

#[test]
fn find_rejects_unknown_roles_and_malformed_inputs() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/find.html"));
    let cases = [
        (json!({}), "find requires query or role"),
        (json!({ "query": "   " }), "query must not be empty"),
        (json!({ "role": "  " }), "role must not be empty"),
        (json!({ "role": "bogus" }), "unknown role: bogus"),
        (json!({ "query": "x", "max": 0 }), "max must be between"),
        (
            json!({ "query": "x", "context": 11 }),
            "context must be at most",
        ),
        (json!({ "query": 42 }), "invalid find"),
        (json!({ "query": "x", "bogus": true }), "invalid find"),
    ];
    for (params, needle) in cases {
        let error = error_of(find(&daemon, &opened.session, params.clone()));
        assert_eq!(
            error.code,
            ErrorCode::MalformedRequest,
            "{params}: {error:?}"
        );
        assert!(
            error.message.contains(needle),
            "{params}: {}",
            error.message
        );
    }
    let unknown_session = error_of(find(&daemon, "s999", json!({ "query": "Save" })));
    assert_eq!(unknown_session.code, ErrorCode::NotFound);
    let missing_session = error_of(send(&daemon, verbs::FIND, None, json!({ "query": "Save" })));
    assert_eq!(missing_session.code, ErrorCode::MalformedRequest);
}
