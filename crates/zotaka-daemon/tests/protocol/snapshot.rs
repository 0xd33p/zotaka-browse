use zotaka_protocol::{ActResult, verbs};

use crate::support::{FixtureServer, navigate, open, refs_in, snapshot, start_daemon};

#[test]
fn open_and_snapshot_return_fields_refs_and_generation() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let url = server.url("/fixture.html");
    let act = open(&daemon, &url);
    assert_eq!(act.url, url);
    assert_eq!(act.title, "Zotaka Fixture");
    assert_eq!(act.generation, 1);
    assert_eq!(act.session, "s1");
    let first = snapshot(&daemon, &act.session);
    assert_eq!(first.url, url);
    assert_eq!(first.title, "Zotaka Fixture");
    assert_eq!(first.generation, 1);
    assert!(first.snapshot.contains(&format!("url: {url}")));
    assert!(first.snapshot.contains("title: Zotaka Fixture"));
    assert!(first.snapshot.contains("generation: 1"));
    assert!(
        first
            .snapshot
            .contains("- heading \"Zotaka Fixture\" [level=1] [ref=e")
    );
    assert!(first.snapshot.contains("- link \"Read the docs\" [ref=e"));
    assert!(first.snapshot.contains("- button \"Subscribe\" [ref=e"));
    assert!(refs_in(&first.snapshot).len() >= 11);
    assert!(!first.truncated);
    assert!(first.estimated_tokens > 0);
    assert_eq!(
        first.estimated_tokens,
        zotaka_protocol::estimate_tokens(&first.snapshot)
    );
    assert!(first.incomplete.is_none());
    assert!(!first.snapshot.contains("[style="));
    assert!(!first.snapshot.contains("[box="));
    let second = snapshot(&daemon, &act.session);
    assert_eq!(first, second);
}

#[test]
fn navigation_increments_generation_and_never_reuses_refs() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let url = server.url("/fixture.html");
    let act = open(&daemon, &url);
    let first = snapshot(&daemon, &act.session);
    let response = navigate(&daemon, Some(&act.session), &url);
    let second_act: ActResult = response.into_result().expect("act result");
    assert_eq!(second_act.session, act.session);
    assert_eq!(second_act.generation, 2);
    let second = snapshot(&daemon, &act.session);
    assert_eq!(second.generation, 2);
    let first_refs = refs_in(&first.snapshot);
    let second_refs = refs_in(&second.snapshot);
    assert!(!first_refs.is_empty());
    assert!(!second_refs.is_empty());
    assert!(first_refs.is_disjoint(&second_refs));
    assert!(second_refs.iter().min().unwrap() > first_refs.iter().max().unwrap());
    let unknown = daemon.request(&zotaka_protocol::Request::new(
        verbs::SNAPSHOT,
        Some(act.session),
        serde_json::json!({ "scope": "e999999" }),
    ));
    assert!(!unknown.ok);
}
