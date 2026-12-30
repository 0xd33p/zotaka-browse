use serde_json::json;
use zotaka_protocol::ActResult;

use super::super::paragraph;
use crate::support::{
    FixtureServer, act_result, cookies, find_ref, navigate, open, snapshot, start_daemon,
};

#[test]
fn samesite_lax_is_omitted_on_cross_site_post_and_sent_same_site() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let set = open(&daemon, &server.localhost_url("/samesite-set"));
    navigate(
        &daemon,
        Some(&set.session),
        &server.url("/samesite-post.html"),
    )
    .into_result::<ActResult>()
    .expect("cross-site post page");
    let text = snapshot(&daemon, &set.session).snapshot;
    let button = find_ref(&text, "button", "Post cross-site");
    let cross = act_result(
        &daemon,
        &set.session,
        json!([{ "op": "click", "ref": button }]),
    );
    assert_eq!(cross.url, server.localhost_url("/echo-post-cookie"));
    let cross_snapshot = snapshot(&daemon, &set.session).snapshot;
    let cross_cookie = paragraph(&cross_snapshot, "cookie=");
    assert!(cross_cookie.contains("none=1"), "{cross_cookie}");
    assert!(!cross_cookie.contains("lax=1"), "{cross_cookie}");
    assert!(!cross_cookie.contains("strict=1"), "{cross_cookie}");

    navigate(
        &daemon,
        Some(&set.session),
        &server.localhost_url("/samesite-post.html"),
    )
    .into_result::<ActResult>()
    .expect("same-site post page");
    let text = snapshot(&daemon, &set.session).snapshot;
    let button = find_ref(&text, "button", "Post cross-site");
    let same = act_result(
        &daemon,
        &set.session,
        json!([{ "op": "click", "ref": button }]),
    );
    assert_eq!(same.url, server.localhost_url("/echo-post-cookie"));
    let same_snapshot = snapshot(&daemon, &set.session).snapshot;
    let same_cookie = paragraph(&same_snapshot, "cookie=");
    for expected in ["strict=1", "lax=1", "none=1"] {
        assert!(same_cookie.contains(expected), "{same_cookie}");
    }
}

#[test]
fn secure_and_prefix_cookies_use_localhost_as_a_secure_context() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.localhost_url("/secure-set"));
    let snap = snapshot(&daemon, &opened.session).snapshot;
    let doc_line = paragraph(&snap, "doc=");
    for expected in [
        "secure=1",
        "__Host-host=1",
        "__Host-nopath=1",
        "__Secure-sec=1",
    ] {
        assert!(doc_line.contains(expected), "{doc_line}");
    }
    for rejected in [
        "secret",
        "__Host-badpath",
        "__Host-baddomain",
        "__Secure-nosecure",
    ] {
        assert!(!doc_line.contains(rejected), "{doc_line}");
    }
    let jar = cookies(&daemon, &opened.session);
    let names = jar["cookies"]
        .as_array()
        .expect("cookies")
        .iter()
        .map(|cookie| cookie["name"].as_str().unwrap_or_default().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(names.len(), 5, "{names:?}");
    for expected in [
        "secure",
        "__Host-host",
        "__Host-nopath",
        "__Secure-sec",
        "secret",
    ] {
        assert!(names.contains(&expected.to_owned()), "{names:?}");
    }
    let echoed: ActResult = navigate(
        &daemon,
        Some(&opened.session),
        &server.localhost_url("/echo-cookie"),
    )
    .into_result()
    .expect("localhost echo");
    for expected in [
        "secure=1",
        "__Host-host=1",
        "__Host-nopath=1",
        "__Secure-sec=1",
        "secret=hidden",
    ] {
        assert!(echoed.title.contains(expected), "{}", echoed.title);
    }
    for rejected in ["__Host-badpath", "__Host-baddomain", "__Secure-nosecure"] {
        assert!(!echoed.title.contains(rejected), "{}", echoed.title);
    }

    let insecure = open(&daemon, &server.url("/secure-set"));
    let insecure_snap = snapshot(&daemon, &insecure.session).snapshot;
    let insecure_doc = paragraph(&insecure_snap, "doc=");
    assert!(!insecure_doc.contains("secure=1"), "{insecure_doc}");
    assert!(!insecure_doc.contains("__Host-host"), "{insecure_doc}");
    assert!(!insecure_doc.contains("__Host-nopath"), "{insecure_doc}");
    assert!(!insecure_doc.contains("__Secure-sec"), "{insecure_doc}");
    let insecure_jar = cookies(&daemon, &insecure.session);
    let insecure_names = insecure_jar["cookies"]
        .as_array()
        .expect("cookies")
        .iter()
        .map(|cookie| cookie["name"].as_str().unwrap_or_default().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(insecure_names.len(), 2, "{insecure_names:?}");
    assert!(
        insecure_names.contains(&"secure".to_owned()),
        "{insecure_names:?}"
    );
    assert!(
        insecure_names.contains(&"secret".to_owned()),
        "{insecure_names:?}"
    );
    let insecure_echo: ActResult = navigate(
        &daemon,
        Some(&insecure.session),
        &server.url("/echo-cookie"),
    )
    .into_result()
    .expect("insecure echo");
    assert!(
        !insecure_echo.title.contains("secure=1"),
        "{}",
        insecure_echo.title
    );
    assert!(
        insecure_echo.title.contains("secret=hidden"),
        "{}",
        insecure_echo.title
    );
}
