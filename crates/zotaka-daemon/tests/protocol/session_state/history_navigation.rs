use serde_json::json;
use zotaka_protocol::{ActResult, ErrorCode, Request, verbs};

use super::paragraph;
use crate::support::{
    FixtureServer, act_result, error_of, find_ref, navigate, open, snapshot, start_daemon,
};

#[test]
fn back_forward_and_reload_refetch_with_fresh_generations_and_keep_state() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/history-doc-a.html"));
    let session = opened.session.clone();
    assert_eq!(opened.title, "History Doc A");
    assert_eq!(opened.generation, 1);
    let first = snapshot(&daemon, &session);
    assert!(paragraph(&first.snapshot, "cookie=").contains("hist=from-a"));
    assert!(paragraph(&first.snapshot, "session=").contains("session=a"));
    assert!(paragraph(&first.snapshot, "local=").contains("local=local-a"));
    assert!(paragraph(&first.snapshot, "state=").contains("state=null"));
    assert!(paragraph(&first.snapshot, "length=").contains("length=1"));

    let second = navigate(&daemon, Some(&session), &server.url("/history-doc-b.html"))
        .into_result::<ActResult>()
        .expect("navigate to B");
    assert_eq!(second.title, "History Doc B");
    assert_eq!(second.generation, 2);
    let b = snapshot(&daemon, &session);
    assert!(paragraph(&b.snapshot, "page=").contains("page=B"));
    assert!(paragraph(&b.snapshot, "cookie=").contains("hist=from-a"));
    assert!(paragraph(&b.snapshot, "session=").contains("session=a"));
    assert!(paragraph(&b.snapshot, "local=").contains("local=local-a"));
    assert!(paragraph(&b.snapshot, "state=").contains("state=null"));
    assert!(paragraph(&b.snapshot, "length=").contains("length=1"));
    let stale_ref = find_ref(&b.snapshot, "button", "On B");

    let back = act_result(&daemon, &session, json!([{ "op": "back" }]));
    assert_eq!(back.url, server.url("/history-doc-a.html"));
    assert_eq!(back.title, "History Doc A");
    assert_eq!(back.generation, 3);
    assert!(back.page_errors.is_empty(), "{:?}", back.page_errors);
    let after_back = snapshot(&daemon, &session);
    assert!(paragraph(&after_back.snapshot, "cookie=").contains("hist=from-a"));
    assert!(paragraph(&after_back.snapshot, "cookie=").contains("histb=from-b"));
    assert!(paragraph(&after_back.snapshot, "session=").contains("session=b"));
    assert!(paragraph(&after_back.snapshot, "local=").contains("local=local-a"));
    assert!(paragraph(&after_back.snapshot, "length=").contains("length=1"));

    let stale = daemon.request(&Request::new(
        verbs::ACT,
        Some(session.clone()),
        json!({ "ops": [{ "op": "click", "ref": stale_ref }] }),
    ));
    let error = error_of(stale);
    assert_eq!(error.code, ErrorCode::StaleRef);
    assert_eq!(error.generation, 3);

    let forward = act_result(&daemon, &session, json!([{ "op": "forward" }]));
    assert_eq!(forward.url, server.url("/history-doc-b.html"));
    assert_eq!(forward.title, "History Doc B");
    assert_eq!(forward.generation, 4);
    let after_forward = snapshot(&daemon, &session);
    assert!(paragraph(&after_forward.snapshot, "cookie=").contains("hist=from-a"));
    assert!(paragraph(&after_forward.snapshot, "cookie=").contains("histb=from-b"));
    assert!(paragraph(&after_forward.snapshot, "session=").contains("session=b"));
    assert!(paragraph(&after_forward.snapshot, "state=").contains("state=null"));
    assert!(paragraph(&after_forward.snapshot, "length=").contains("length=1"));

    let reload = act_result(&daemon, &session, json!([{ "op": "reload" }]));
    assert_eq!(reload.url, server.url("/history-doc-b.html"));
    assert_eq!(reload.title, "History Doc B");
    assert_eq!(reload.generation, 5);
    let after_reload = snapshot(&daemon, &session);
    assert!(paragraph(&after_reload.snapshot, "cookie=").contains("hist=from-a"));
    assert!(paragraph(&after_reload.snapshot, "cookie=").contains("histb=from-b"));
    assert!(paragraph(&after_reload.snapshot, "session=").contains("session=b"));
    assert!(paragraph(&after_reload.snapshot, "local=").contains("local=local-a"));
    assert!(paragraph(&after_reload.snapshot, "length=").contains("length=1"));

    let back_again = act_result(&daemon, &session, json!([{ "op": "back" }]));
    assert_eq!(back_again.url, server.url("/history-doc-a.html"));
    assert_eq!(back_again.generation, 6);
    let forward_again = act_result(&daemon, &session, json!([{ "op": "forward" }]));
    assert_eq!(forward_again.url, server.url("/history-doc-b.html"));
    assert_eq!(forward_again.generation, 7);
}

#[test]
fn redirects_record_final_urls_and_single_document_history_resets_on_navigation() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/history-reset-a.html"));
    let session = opened.session.clone();
    assert_eq!(opened.title, "Reset A");
    assert_eq!(opened.url, server.url("/history-reset-a.html?step=1"));
    let a = snapshot(&daemon, &session);
    assert!(
        a.snapshot.contains("- paragraph \"state={\\\"a\\\":1}\""),
        "{}",
        a.snapshot
    );
    assert!(
        a.snapshot.contains("- paragraph \"length=2\""),
        "{}",
        a.snapshot
    );

    let b = navigate(
        &daemon,
        Some(&session),
        &server.url("/history-reset-b.html"),
    )
    .into_result::<ActResult>()
    .expect("navigate to reset B");
    assert_eq!(b.title, "Reset B");
    let b_snapshot = snapshot(&daemon, &session);
    assert!(
        b_snapshot.snapshot.contains("- paragraph \"state=null\""),
        "{}",
        b_snapshot.snapshot
    );
    assert!(
        b_snapshot.snapshot.contains("- paragraph \"length=1\""),
        "{}",
        b_snapshot.snapshot
    );

    let redirected = navigate(&daemon, Some(&session), &server.url("/redirect/303"))
        .into_result::<ActResult>()
        .expect("navigate through redirect");
    assert_eq!(redirected.title, "Echo Request");
    assert_eq!(redirected.url, server.url("/echo-request?status=303"));

    let back = act_result(&daemon, &session, json!([{ "op": "back" }]));
    assert_eq!(back.title, "Reset B");
    assert_eq!(back.url, server.url("/history-reset-b.html"));
    let forward = act_result(&daemon, &session, json!([{ "op": "forward" }]));
    assert_eq!(forward.title, "Echo Request");
    assert_eq!(forward.url, server.url("/echo-request?status=303"));
    let reload = act_result(&daemon, &session, json!([{ "op": "reload" }]));
    assert_eq!(reload.title, "Echo Request");
    assert_eq!(reload.url, server.url("/echo-request?status=303"));
}
