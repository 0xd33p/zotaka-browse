use serde_json::json;
use zotaka_protocol::{ActResult, ErrorCode};

use crate::support::{
    FixtureServer, act_result, cookies, error_of, find_ref, navigate, open, snapshot, start_daemon,
};

#[test]
fn redirect_matrix_applies_fetch_method_rules_for_get_and_post() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/redirect-matrix.html"));
    for method in ["GET", "POST"] {
        for status in ["301", "302", "303", "307", "308"] {
            navigate(
                &daemon,
                Some(&opened.session),
                &server.url("/redirect-matrix.html"),
            )
            .into_result::<ActResult>()
            .expect("matrix page");
            let text = snapshot(&daemon, &opened.session).snapshot;
            let button = find_ref(&text, "button", &format!("Go {status} {method}"));
            let result = act_result(
                &daemon,
                &opened.session,
                json!([{ "op": "click", "ref": button }]),
            );
            assert_eq!(result.title, "Echo Request", "{method} {status}");
            assert_eq!(
                result.url,
                server.url(&format!("/echo-request?status={status}")),
                "{method} {status}"
            );
            let after = snapshot(&daemon, &opened.session).snapshot;
            let expected_method = if method == "POST" && matches!(status, "307" | "308") {
                "POST"
            } else {
                "GET"
            };
            assert!(
                after.contains(&format!("- paragraph \"method={expected_method}\"")),
                "{method} {status}:\n{after}"
            );
            let expected_body = if expected_method == "POST" {
                format!("- paragraph \"body=marker=post-{status}&go=go-{status}\"")
            } else {
                "- paragraph \"body=\"".to_owned()
            };
            assert!(
                after.contains(&expected_body),
                "{method} {status} expected {expected_body}:\n{after}"
            );
        }
    }
}

#[test]
fn cookies_from_every_redirect_hop_apply_before_the_next_request() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/hop/first"));
    assert_eq!(opened.title, "Echo Request");
    assert_eq!(opened.url, server.url("/echo-request?status=303"));
    let after = snapshot(&daemon, &opened.session).snapshot;
    assert!(
        after.contains("- paragraph \"cookie=hop1=one; hop2=two\""),
        "{after}"
    );
}

#[test]
fn cookies_from_completed_hops_survive_a_later_hop_failure() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/fixture.html"));
    let error = error_of(navigate(
        &daemon,
        Some(&opened.session),
        &server.url("/hop/fail"),
    ));
    assert_eq!(error.code, ErrorCode::FetchFailed);
    let jar = cookies(&daemon, &opened.session);
    assert!(
        jar["cookies"]
            .as_array()
            .expect("cookies")
            .iter()
            .any(|cookie| cookie["name"] == "hopfail" && cookie["value"] == "1"),
        "{jar}"
    );
}
