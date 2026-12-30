use serde_json::Value;
use zotaka_protocol::{ActResult, PageErrorKind, Request, verbs};

use crate::support::{
    FixtureServer, cookies, navigate, open, snapshot, start_daemon, start_daemon_with_args,
};

#[test]
fn fetch_post_bodies_default_content_types_and_cookies_work() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/fetch-post.html"));
    assert_eq!(opened.title, "Fetch Post Done");
    assert!(opened.page_errors.is_empty(), "{:?}", opened.page_errors);
    let result = snapshot(&daemon, &opened.session);
    for expected in [
        "- paragraph \"text.status=200\"",
        "- paragraph \"text.method=POST\"",
        "- paragraph \"text.contentType=text/plain;charset=UTF-8\"",
        "- paragraph \"text.body=plain body\"",
        "- paragraph \"urlencoded.status=200\"",
        "- paragraph \"urlencoded.method=POST\"",
        "- paragraph \"urlencoded.contentType=application/x-www-form-urlencoded;charset=UTF-8\"",
        "- paragraph \"urlencoded.body=name=Ada+Lovelace&role=engineer\"",
        "- paragraph \"json.status=200\"",
        "- paragraph \"json.method=POST\"",
        "- paragraph \"json.contentType=application/json\"",
        "- paragraph \"json.body={\\\"user\\\":\\\"ada\\\",\\\"count\\\":2}\"",
        "- paragraph \"cookie=fetchsid=fetch-cookie\"",
        "- paragraph \"methodError=TypeError:unsupported\"",
        "- paragraph \"bodyError=TypeError:unsupported\"",
    ] {
        assert!(
            result.snapshot.contains(expected),
            "missing {expected} in snapshot:\n{}",
            result.snapshot
        );
    }
    assert!(
        result.snapshot.contains("documentCookie=")
            && result.snapshot.contains("fetchsid=fetch-cookie"),
        "{}",
        result.snapshot
    );
    let jar: Value = cookies(&daemon, &opened.session);
    assert!(
        jar["cookies"]
            .as_array()
            .expect("cookies")
            .iter()
            .any(|cookie| cookie["name"] == "fetchsid" && cookie["value"] == "fetch-cookie"),
        "{jar}"
    );
    let network: Value = daemon
        .request(&Request::new(
            verbs::NETWORK,
            Some(opened.session.clone()),
            Value::Null,
        ))
        .into_result()
        .expect("network result");
    let posts: Vec<&Value> = network["requests"]
        .as_array()
        .expect("requests")
        .iter()
        .filter(|request| request["method"] == "POST")
        .collect();
    assert_eq!(posts.len(), 3, "{network}");
    assert!(
        posts
            .iter()
            .all(|request| request["kind"] == "fetch" && request["status"] == 200),
        "{network}"
    );
}

#[test]
fn fetch_unsupported_method_and_body_type_become_typed_page_errors() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/fetch-errors.html"));
    assert_eq!(opened.title, "Fetch Errors");
    assert_eq!(opened.page_errors.len(), 2, "{:?}", opened.page_errors);
    for error in &opened.page_errors {
        assert_eq!(error.kind, PageErrorKind::Unsupported, "{error:?}");
    }
    assert!(
        opened
            .page_errors
            .iter()
            .any(|error| error.message.contains("PUT")),
        "{:?}",
        opened.page_errors
    );
    assert!(
        opened
            .page_errors
            .iter()
            .any(|error| error.message.contains("body type")),
        "{:?}",
        opened.page_errors
    );
}

#[test]
fn fetch_request_body_cap_rejects_oversized_posts() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon_with_args(&["--max-request-body-bytes", "8"]);
    let opened = open(&daemon, &server.url("/fetch-post.html"));
    assert_eq!(opened.title, "Fetch Post Done");
    let result = snapshot(&daemon, &opened.session);
    assert!(
        result
            .snapshot
            .contains("- paragraph \"text.error=TypeError\""),
        "{}",
        result.snapshot
    );
    assert!(
        !result.snapshot.contains("text.status=200"),
        "{}",
        result.snapshot
    );
}

#[test]
fn xhr_post_sends_body_and_response_cookie_is_used_by_later_navigation() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/xhr-post.html"));
    assert_eq!(opened.title, "XHR Post Done");
    assert!(opened.page_errors.is_empty(), "{:?}", opened.page_errors);
    let result = snapshot(&daemon, &opened.session);
    for expected in [
        "- paragraph \"status=200\"",
        "- paragraph \"method=POST\"",
        "- paragraph \"contentType=application/json\"",
        "- paragraph \"body={\\\"xhr\\\":\\\"body\\\"}\"",
    ] {
        assert!(
            result.snapshot.contains(expected),
            "missing {expected} in snapshot:\n{}",
            result.snapshot
        );
    }
    let jar: Value = cookies(&daemon, &opened.session);
    assert!(
        jar["cookies"]
            .as_array()
            .expect("cookies")
            .iter()
            .any(|cookie| cookie["name"] == "xhrsid" && cookie["value"] == "xhr-cookie"),
        "{jar}"
    );
    let next: ActResult = navigate(&daemon, Some(&opened.session), &server.url("/echo-cookie"))
        .into_result()
        .expect("navigate echo-cookie");
    assert!(
        next.title.contains("xhrsid=xhr-cookie"),
        "title: {}",
        next.title
    );
}
