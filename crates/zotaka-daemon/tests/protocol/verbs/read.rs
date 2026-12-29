use serde_json::json;
use zotaka_protocol::{ErrorCode, ReadResult, verbs};

use super::{read, send};
use crate::support::{FixtureServer, error_of, open, start_daemon};

#[test]
fn read_markdown_and_text_return_article_without_refs() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/article.html"));

    let markdown: ReadResult = read(&daemon, &opened.session, json!({}))
        .into_result()
        .expect("read markdown");
    assert_eq!(markdown.session, opened.session);
    assert_eq!(markdown.url, server.url("/article.html"));
    assert_eq!(markdown.title, "Article Fixture");
    assert_eq!(markdown.extract, "markdown");
    assert_eq!(markdown.revision, opened.revision);
    let content = &markdown.content;
    for expected in [
        "# Article Heading",
        "**Zotaka**",
        "## Section One",
        "[a link](/docs)",
        "*emphasis*",
        "`inline()`",
        "- First point\n- Second point",
        "> A quoted line.",
        "```\nfixture.example(1)\n```",
        "![Zotaka logo](/logo.svg)",
        "End of article.",
    ] {
        assert!(
            content.contains(expected),
            "missing {expected:?} in:\n{content}"
        );
    }
    for forbidden in [
        "[ref=",
        "Hidden paragraph",
        "Display none paragraph",
        "script should not appear",
        "- heading",
    ] {
        assert!(
            !content.contains(forbidden),
            "unexpected {forbidden:?} in:\n{content}"
        );
    }
    assert!(!content.trim().is_empty());

    let text: ReadResult = read(&daemon, &opened.session, json!({ "extract": "text" }))
        .into_result()
        .expect("read text");
    assert_eq!(text.extract, "text");
    assert_eq!(text.revision, opened.revision);
    for expected in [
        "Article Heading",
        "By Zotaka maintainers",
        "First paragraph with a link and emphasis and inline().",
        "First point",
        "Second point",
        "A quoted line.",
        "fixture.example(1)",
        "End of article.",
    ] {
        assert!(
            text.content.contains(expected),
            "missing {expected:?} in:\n{}",
            text.content
        );
    }
    for forbidden in [
        "[ref=",
        "**",
        "[a link]",
        "`inline()`",
        "Hidden paragraph",
        "Display none paragraph",
        "script should not appear",
    ] {
        assert!(
            !text.content.contains(forbidden),
            "unexpected {forbidden:?} in:\n{}",
            text.content
        );
    }
    let markdown_again: ReadResult =
        read(&daemon, &opened.session, json!({ "extract": "markdown" }))
            .into_result()
            .expect("read markdown explicit");
    assert_eq!(markdown_again.content, markdown.content);
    assert_eq!(snapshot_revision(&daemon, &opened.session), opened.revision);
}

fn snapshot_revision(daemon: &crate::support::DaemonProcess, session: &str) -> u64 {
    crate::support::snapshot(daemon, session).revision
}

#[test]
fn read_rejects_unsupported_extracts_and_malformed_inputs() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/article.html"));
    let unsupported = error_of(read(
        &daemon,
        &opened.session,
        json!({ "extract": "schema" }),
    ));
    assert_eq!(unsupported.code, ErrorCode::Unsupported);
    assert!(
        unsupported.message.contains("schema"),
        "{}",
        unsupported.message
    );
    assert_eq!(
        unsupported.session.as_deref(),
        Some(opened.session.as_str())
    );
    let wrong_type = error_of(read(&daemon, &opened.session, json!({ "extract": 42 })));
    assert_eq!(wrong_type.code, ErrorCode::MalformedRequest);
    let unknown_field = error_of(read(&daemon, &opened.session, json!({ "mode": "text" })));
    assert_eq!(unknown_field.code, ErrorCode::MalformedRequest);
    let unknown_session = error_of(read(&daemon, "s999", json!({})));
    assert_eq!(unknown_session.code, ErrorCode::NotFound);
    let missing_session = error_of(send(&daemon, verbs::READ, None, json!({})));
    assert_eq!(missing_session.code, ErrorCode::MalformedRequest);
}
