use std::collections::HashSet;

use zotaka_core::Page;
use zotaka_protocol::SnapshotOptions;

const FIXTURE: &str = include_str!("../../zotaka-daemon/tests/fixtures/fixture.html");
const URL: &str = "http://127.0.0.1:9/fixture.html";

fn loaded_page() -> Page {
    let mut page = Page::new();
    page.load(URL, FIXTURE.as_bytes()).unwrap();
    page
}

fn refs_in(snapshot: &str) -> HashSet<u64> {
    let mut refs = HashSet::new();
    let mut rest = snapshot;
    while let Some(start) = rest.find("[ref=e") {
        let after = &rest[start + 6..];
        let digits: String = after
            .chars()
            .take_while(|character| character.is_ascii_digit())
            .collect();
        refs.insert(digits.parse().unwrap());
        rest = after;
    }
    refs
}

#[test]
fn snapshot_contains_header_roles_names_and_refs() {
    let mut page = loaded_page();
    let snapshot = page.snapshot(&SnapshotOptions::default()).unwrap();
    assert_eq!(snapshot.url, URL);
    assert_eq!(snapshot.title, "Zotaka Fixture");
    assert_eq!(snapshot.generation, 1);
    let text = &snapshot.text;
    assert!(text.contains(&format!("url: {URL}")));
    assert!(text.contains("title: Zotaka Fixture"));
    assert!(text.contains("generation: 1"));
    assert!(text.contains("- heading \"Zotaka Fixture\" [level=1] [ref=e"));
    assert!(text.contains("- paragraph \"Static fixture for the walking skeleton.\" [ref=e"));
    assert!(text.contains("- navigation \"Primary\" [ref=e"));
    assert!(text.contains("- link \"Read the docs\" [ref=e"));
    assert!(text.contains("- link \"About Zotaka\" [ref=e"));
    assert!(text.contains("- textbox \"Email\" [ref=e"));
    assert!(text.contains("- checkbox \"Send updates\" [ref=e"));
    assert!(text.contains("- button \"Subscribe\" [ref=e"));
    assert!(text.contains("- img \"Zotaka logo\" [ref=e"));
    assert!(refs_in(text).len() >= 11);
}

#[test]
fn repeated_snapshot_returns_identical_text_and_refs() {
    let mut page = loaded_page();
    let first = page.snapshot(&SnapshotOptions::default()).unwrap();
    let second = page.snapshot(&SnapshotOptions::default()).unwrap();
    assert_eq!(first, second);
    assert!(!refs_in(&first.text).is_empty());
}

#[test]
fn invalid_utf8_decodes_with_replacement_characters() {
    let mut page = Page::new();
    page.load_with_ref_floor_and_content_type(
        URL,
        b"<html><head><title>Bad \xff byte</title></head><body><p>bad \xfe byte</p></body></html>",
        Some("text/html; charset=utf-8"),
        0,
    )
    .unwrap();
    assert_eq!(page.generation(), 1);
    let snapshot = page.snapshot(&SnapshotOptions::default()).unwrap();
    assert_eq!(snapshot.title, "Bad \u{fffd} byte");
    assert!(
        snapshot.text.contains("bad \u{fffd} byte"),
        "{}",
        snapshot.text
    );
}

#[test]
fn navigation_increments_generation_and_never_reuses_refs() {
    let mut page = loaded_page();
    let first = page.snapshot(&SnapshotOptions::default()).unwrap();
    let first_refs = refs_in(&first.text);
    page.load("http://127.0.0.1:9/next.html", FIXTURE.as_bytes())
        .unwrap();
    let second = page.snapshot(&SnapshotOptions::default()).unwrap();
    assert_eq!(second.generation, 2);
    let second_refs = refs_in(&second.text);
    assert!(!first_refs.is_empty());
    assert!(!second_refs.is_empty());
    assert!(first_refs.is_disjoint(&second_refs));
    assert!(second_refs.iter().min().unwrap() > first_refs.iter().max().unwrap());
}
