use zotaka_protocol::ActResult;

use super::{cookie, paragraph};
use crate::support::{FixtureServer, cookies, navigate, open, snapshot, start_daemon};

mod behaviour;

#[test]
fn samesite_distinguishes_same_site_and_cross_site_requests() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let set = open(&daemon, &server.localhost_url("/samesite-set"));
    assert_eq!(set.title, "SameSite Set");
    let jar = cookies(&daemon, &set.session);
    assert_eq!(jar["cookies"].as_array().expect("cookies").len(), 3);
    for name in ["strict", "lax", "none"] {
        let entry = cookie(&jar, name);
        assert_eq!(entry["domain"], "localhost");
        assert_eq!(entry["value"], "1");
    }

    let same = navigate(
        &daemon,
        Some(&set.session),
        &server.localhost_url("/samesite-same.html"),
    )
    .into_result::<ActResult>()
    .expect("same-site page");
    assert_eq!(same.title, "Same Site");
    assert!(same.page_errors.is_empty(), "{:?}", same.page_errors);
    let same_snapshot = snapshot(&daemon, &set.session);
    let same_line = paragraph(&same_snapshot.snapshot, "same=");
    for name in ["strict=1", "lax=1", "none=1"] {
        assert!(same_line.contains(name), "{same_line}");
    }

    let cross = navigate(
        &daemon,
        Some(&set.session),
        &server.url("/samesite-cross.html"),
    )
    .into_result::<ActResult>()
    .expect("cross-site page");
    assert_eq!(cross.title, "Cross Site");
    assert!(cross.page_errors.is_empty(), "{:?}", cross.page_errors);
    let cross_snapshot = snapshot(&daemon, &set.session);
    let cross_line = paragraph(&cross_snapshot.snapshot, "cross=");
    assert!(cross_line.contains("none=1"), "{cross_line}");
    assert!(!cross_line.contains("strict=1"), "{cross_line}");
    assert!(!cross_line.contains("lax=1"), "{cross_line}");

    let cross_nav = navigate(
        &daemon,
        Some(&set.session),
        &server.localhost_url("/echo-cookie"),
    )
    .into_result::<ActResult>()
    .expect("cross-site top-level navigation");
    assert!(cross_nav.title.contains("lax=1"), "{}", cross_nav.title);
    assert!(cross_nav.title.contains("none=1"), "{}", cross_nav.title);
    assert!(!cross_nav.title.contains("strict=1"), "{}", cross_nav.title);

    let same_nav = navigate(
        &daemon,
        Some(&set.session),
        &server.localhost_url("/echo-cookie?check=2"),
    )
    .into_result::<ActResult>()
    .expect("same-site top-level navigation");
    assert!(same_nav.title.contains("strict=1"), "{}", same_nav.title);
    assert!(same_nav.title.contains("lax=1"), "{}", same_nav.title);
    assert!(same_nav.title.contains("none=1"), "{}", same_nav.title);
}

#[test]
fn cookie_edges_cover_http_only_path_overwrite_and_expiry() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/cookie-edge.html"));
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    assert_eq!(act.title, "Cookie Edge");
    let result = snapshot(&daemon, &act.session);
    let doc_line = paragraph(&result.snapshot, "doc=");
    assert!(doc_line.contains("visible=1"), "{doc_line}");
    assert!(doc_line.contains("client=two"), "{doc_line}");
    for hidden in ["guard", "scoped", "gone", "stale", "temp"] {
        assert!(!doc_line.contains(hidden), "{doc_line}");
    }

    let jar = cookies(&daemon, &act.session);
    let names = jar["cookies"]
        .as_array()
        .expect("cookies")
        .iter()
        .map(|cookie| cookie["name"].as_str().unwrap_or_default().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(names.len(), 4, "{names:?}");
    assert!(names.contains(&"visible".to_owned()), "{names:?}");
    assert!(names.contains(&"guard".to_owned()), "{names:?}");
    assert!(names.contains(&"scoped".to_owned()), "{names:?}");
    assert!(names.contains(&"client".to_owned()), "{names:?}");
    assert_eq!(cookie(&jar, "guard")["value"], "hidden");
    assert_eq!(cookie(&jar, "guard")["httpOnly"], true);
    assert_eq!(cookie(&jar, "scoped")["path"], "/admin");
    assert_eq!(cookie(&jar, "client")["value"], "two");

    let admin: ActResult = navigate(
        &daemon,
        Some(&act.session),
        &server.url("/admin/echo-cookie"),
    )
    .into_result()
    .expect("admin echo");
    assert!(admin.title.contains("scoped=admin"), "{}", admin.title);
    assert!(admin.title.contains("visible=1"), "{}", admin.title);
    assert!(admin.title.contains("guard=hidden"), "{}", admin.title);
    let other: ActResult = navigate(
        &daemon,
        Some(&act.session),
        &server.url("/other/echo-cookie"),
    )
    .into_result()
    .expect("other echo");
    assert!(!other.title.contains("scoped=admin"), "{}", other.title);
    assert!(other.title.contains("visible=1"), "{}", other.title);
}
