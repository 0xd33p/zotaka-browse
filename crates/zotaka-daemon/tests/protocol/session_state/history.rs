use zotaka_protocol::ActResult;

use super::paragraph;
use crate::support::{FixtureServer, navigate, open, snapshot, start_daemon};

#[test]
fn pushstate_popstate_and_reload_preserve_history() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/history.html"));
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    assert_eq!(act.title, "History Done");
    let pushed = server.url("/history.html?step=3");
    assert_eq!(act.url, pushed);
    let result = snapshot(&daemon, &act.session);
    assert_eq!(result.url, pushed);
    assert!(
        result
            .snapshot
            .contains("- paragraph \"url=/history.html?step=3\""),
        "{}",
        result.snapshot
    );
    assert!(
        result
            .snapshot
            .contains("- paragraph \"state={\\\"step\\\":3}\""),
        "{}",
        result.snapshot
    );
    assert!(
        result.snapshot.contains("- paragraph \"length=2\""),
        "{}",
        result.snapshot
    );
    let events = paragraph(&result.snapshot, "events=");
    let first = events
        .find("pop:null@/history.html")
        .expect("back popstate");
    let second = events
        .find("after-back:/history.html:null")
        .expect("after back");
    let third = events
        .find("pop:3@/history.html?step=3")
        .expect("forward popstate");
    let fourth = events
        .find("after-forward:/history.html?st")
        .expect("after forward");
    assert!(
        first < second && second < third && third < fourth,
        "{events}"
    );

    let reload = navigate(&daemon, Some(&act.session), &server.url("/history.html"))
        .into_result::<ActResult>()
        .expect("history reload");
    assert_eq!(reload.generation, 2);
    assert_eq!(reload.title, "History Reloaded");
    assert_eq!(reload.url, pushed);
    let reloaded = snapshot(&daemon, &act.session);
    assert_eq!(reloaded.url, pushed);
    assert!(
        reloaded
            .snapshot
            .contains("- paragraph \"state={\\\"step\\\":3}\""),
        "{}",
        reloaded.snapshot
    );
    assert!(
        reloaded.snapshot.contains("- paragraph \"length=2\""),
        "{}",
        reloaded.snapshot
    );
    assert!(
        reloaded.snapshot.contains("- paragraph \"events=\""),
        "{}",
        reloaded.snapshot
    );
}

#[test]
fn history_url_validation_location_fields_and_errors_are_typed() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let url = server.url("/history-errors.html?x=1#frag");
    let act = open(&daemon, &url);
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    assert_eq!(act.title, "History Errors");
    assert_eq!(act.url, url);
    let result = snapshot(&daemon, &act.session);
    for expected in [
        "- paragraph \"cross=SecurityError\"",
        "- paragraph \"cyclic=DataCloneError\"",
        "- paragraph \"function=DataCloneError\"",
        "- paragraph \"url=/history-errors.html?x=1\"",
        "- paragraph \"state=null\"",
        &format!("- paragraph \"href={url}\""),
        &format!("- paragraph \"origin={}\"", server.url("")),
        "- paragraph \"protocol=http:\"",
        &format!(
            "- paragraph \"host={}\"",
            url.trim_start_matches("http://")
                .split('/')
                .next()
                .unwrap_or("")
        ),
        "- paragraph \"hostname=127.0.0.1\"",
        &format!(
            "- paragraph \"port={}\"",
            server.url("").rsplit(':').next().unwrap_or("")
        ),
        "- paragraph \"pathname=/history-errors.html\"",
        "- paragraph \"search=?x=1\"",
        "- paragraph \"hash=#frag\"",
        &format!("- paragraph \"string={url}\""),
        "- paragraph \"reload=function\"",
    ] {
        assert!(
            result.snapshot.contains(expected),
            "missing {expected} in:\n{}",
            result.snapshot
        );
    }
}
