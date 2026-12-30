use std::collections::HashSet;

use zotaka_core::Page;
use zotaka_protocol::{SnapshotOptions, estimate_tokens};

const URL: &str = "http://127.0.0.1:9/page.html";
const STYLED: &str = include_str!("../../zotaka-daemon/tests/fixtures/styled.html");
const FRONT_PAGE: &str = include_str!("../../zotaka-daemon/tests/fixtures/front-page.html");
const INCOMPLETE: &str = include_str!("../../zotaka-daemon/tests/fixtures/incomplete.html");

fn page_with(html: &str) -> Page {
    let mut page = Page::new();
    page.load(URL, html.as_bytes()).unwrap();
    page
}

fn refs_in(snapshot: &str) -> Vec<String> {
    let mut refs = Vec::new();
    let mut rest = snapshot;
    while let Some(start) = rest.find("[ref=") {
        let after = &rest[start + 5..];
        if let Some(end) = after.find(']') {
            refs.push(after[..end].to_owned());
        }
        rest = after;
    }
    refs
}

#[test]
fn default_snapshot_omits_geometry_and_geometry_restores_it() {
    let mut page = page_with(STYLED);
    let default = page.snapshot(&SnapshotOptions::default()).unwrap();
    for forbidden in ["[style=", "[box=", "[lines=", "[text=", "[line-sizes="] {
        assert!(
            !default.text.contains(forbidden),
            "default snapshot should omit {forbidden}:\n{}",
            default.text
        );
    }
    assert!(
        default
            .text
            .contains("- heading \"Styled Fixture\" [level=1] [ref=e")
    );
    assert!(default.text.contains("- paragraph \"Hero copy\" [ref=e"));
    assert!(!default.truncated);
    assert_eq!(default.estimated_tokens, estimate_tokens(&default.text));

    let geometry = page
        .snapshot(&SnapshotOptions {
            geometry: true,
            ..SnapshotOptions::default()
        })
        .unwrap();
    assert!(
        geometry.text.contains(
            "[style=color=#336699;font-size=20px;display=block;background-color=#f0f0f0]"
        )
    );
    assert!(geometry.text.contains("[box=0,0 300x120]"));
    assert!(geometry.text.contains("[lines=2]"));
    assert!(geometry.text.contains("[line-sizes="));
    assert!(geometry.estimated_tokens > default.estimated_tokens);
}

#[test]
fn duplicate_parent_child_names_are_removed_but_refs_and_structure_remain() {
    let mut page = page_with(
        r#"<html><body>
        <section aria-label="Settings"><h2>Settings</h2><p>Body text</p></section>
        <ul><li><a href="/story">Story title</a></li></ul>
        </body></html>"#,
    );
    let snapshot = page.snapshot(&SnapshotOptions::default()).unwrap();
    assert_eq!(
        snapshot.text.matches("\"Settings\"").count(),
        1,
        "{}",
        snapshot.text
    );
    assert_eq!(
        snapshot.text.matches("\"Story title\"").count(),
        1,
        "{}",
        snapshot.text
    );
    assert!(
        snapshot.text.contains("- region [ref=e"),
        "{}",
        snapshot.text
    );
    assert!(
        snapshot
            .text
            .contains("- heading \"Settings\" [level=2] [ref=e"),
        "{}",
        snapshot.text
    );
    assert!(
        snapshot.text.contains("- listitem [ref=e"),
        "{}",
        snapshot.text
    );
    assert!(
        snapshot.text.contains("- link \"Story title\" [ref=e"),
        "{}",
        snapshot.text
    );
    assert_eq!(refs_in(&snapshot.text).len(), 6);
}

#[test]
fn max_tokens_trims_deep_noninteractive_leaves_and_keeps_ancestors_and_refs_valid() {
    let mut html = String::from("<html><head><title>Budget</title></head><body><h1>Top</h1><ul>");
    for index in 0..200 {
        html.push_str(&format!("<li>Filler item number {index} with text</li>"));
    }
    html.push_str("</ul><p><a href=\"/target\">Target link</a></p></body></html>");
    let mut page = page_with(&html);
    let full = page.snapshot(&SnapshotOptions::default()).unwrap();
    let budget = 220;
    let trimmed = page
        .snapshot(&SnapshotOptions {
            max_tokens: Some(budget),
            ..SnapshotOptions::default()
        })
        .unwrap();
    assert!(trimmed.truncated);
    assert!(
        trimmed.estimated_tokens <= budget as u64,
        "estimated {} over budget {budget}",
        trimmed.estimated_tokens
    );
    assert_eq!(trimmed.estimated_tokens, estimate_tokens(&trimmed.text));
    assert!(trimmed.text.len() < full.text.len());
    assert!(
        trimmed.text.contains("- link \"Target link\" [ref=e"),
        "{}",
        trimmed.text
    );
    assert!(
        trimmed.text.contains("- paragraph [ref=e"),
        "{}",
        trimmed.text
    );
    let refs = refs_in(&trimmed.text);
    assert!(!refs.is_empty());
    let unique: HashSet<&String> = refs.iter().collect();
    assert_eq!(unique.len(), refs.len());
    for reference in refs {
        assert!(
            page.resolve_ref(&reference).is_ok(),
            "ref {reference} from trimmed snapshot must resolve"
        );
    }
}

#[test]
fn incomplete_snapshot_reports_reasons_and_warns_in_text() {
    let mut page = page_with(INCOMPLETE);
    let snapshot = page.snapshot(&SnapshotOptions::default()).unwrap();
    let incomplete = snapshot.incomplete.expect("incomplete flag");
    assert_eq!(incomplete.reasons, vec!["canvas", "iframe", "shadow-root"]);
    assert!(
        snapshot
            .text
            .contains("warning: snapshot incomplete: canvas, iframe, shadow-root"),
        "{}",
        snapshot.text
    );
    assert!(snapshot.text.contains("- button \"Continue\" [ref=e"));
    let mut complete = page_with(STYLED);
    assert!(
        complete
            .snapshot(&SnapshotOptions::default())
            .unwrap()
            .incomplete
            .is_none()
    );
}

#[test]
fn front_page_default_snapshot_is_at_most_a_quarter_of_geometry_output() {
    let mut page = page_with(FRONT_PAGE);
    let default = page.snapshot(&SnapshotOptions::default()).unwrap();
    let geometry = page
        .snapshot(&SnapshotOptions {
            geometry: true,
            ..SnapshotOptions::default()
        })
        .unwrap();
    assert!(
        default.text.len() * 4 <= geometry.text.len(),
        "default {} bytes vs geometry {} bytes",
        default.text.len(),
        geometry.text.len()
    );
    assert_eq!(default.estimated_tokens, estimate_tokens(&default.text));
    assert_eq!(geometry.estimated_tokens, estimate_tokens(&geometry.text));
}
