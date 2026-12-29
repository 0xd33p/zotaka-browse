use serde_json::Value;

use super::{assert_envelope, open_json};
use crate::support::{DaemonGuard, FixtureServer, run_cli, stderr_of, stdout_of};

#[test]
fn read_cli_emits_markdown_text_and_error_envelopes() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let article = open_json(&socket, &server.url("/article.html"));
    let markdown = run_cli(&["read", "--json", "--socket", &socket]);
    assert!(
        markdown.status.success(),
        "stderr: {}",
        stderr_of(&markdown)
    );
    let markdown_value: Value = serde_json::from_str(&stdout_of(&markdown)).expect("read json");
    assert_eq!(markdown_value["session"], article["session"]);
    assert_eq!(markdown_value["extract"], "markdown");
    let content = markdown_value["content"].as_str().expect("content");
    assert!(content.contains("# Article Heading"), "{content}");
    assert!(content.contains("[a link](/docs)"), "{content}");
    assert!(!content.contains("[ref="), "{content}");
    assert_eq!(markdown_value["revision"], article["revision"]);

    let text = run_cli(&["read", "--extract", "text", "--json", "--socket", &socket]);
    assert!(text.status.success(), "stderr: {}", stderr_of(&text));
    let text_value: Value = serde_json::from_str(&stdout_of(&text)).expect("read json");
    assert_eq!(text_value["extract"], "text");
    let text_content = text_value["content"].as_str().expect("content");
    assert!(text_content.contains("Article Heading"), "{text_content}");
    assert!(!text_content.contains("**"), "{text_content}");
    assert!(!text_content.contains("[ref="), "{text_content}");

    let human_read = run_cli(&["read", "--extract", "text", "--socket", &socket]);
    assert!(
        human_read.status.success(),
        "stderr: {}",
        stderr_of(&human_read)
    );
    assert_eq!(stdout_of(&human_read).trim_end(), text_content.trim_end());

    let bad_extract = run_cli(&["read", "--extract", "schema", "--json", "--socket", &socket]);
    assert!(!bad_extract.status.success());
    let value: Value = serde_json::from_str(&stdout_of(&bad_extract)).expect("error json");
    assert_envelope(&value, "unsupported");
}

#[test]
fn find_cli_emits_matches_context_and_error_envelopes() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let found_page = open_json(&socket, &server.url("/find.html"));
    let found = run_cli(&["find", "Save", "--json", "--socket", &socket]);
    assert!(found.status.success(), "stderr: {}", stderr_of(&found));
    let found_value: Value = serde_json::from_str(&stdout_of(&found)).expect("find json");
    assert_eq!(found_value["session"], found_page["session"]);
    let matches = found_value["matches"].as_array().expect("matches");
    assert_eq!(matches.len(), 1, "{found_value}");
    assert_eq!(matches[0]["role"], "button");
    assert_eq!(matches[0]["name"], "Save changes");
    assert!(
        matches[0]["ref"]
            .as_str()
            .is_some_and(|reference| reference.starts_with('e'))
    );
    assert!(
        matches[0]["context"]
            .as_array()
            .is_some_and(|context| !context.is_empty())
    );
    assert_eq!(found_value["truncated"], false);

    let human_find = run_cli(&["find", "Save", "--socket", &socket]);
    assert!(
        human_find.status.success(),
        "stderr: {}",
        stderr_of(&human_find)
    );
    let find_text = stdout_of(&human_find);
    assert!(find_text.contains("button \"Save changes\""), "{find_text}");
    assert!(find_text.contains("heading \"Settings\""), "{find_text}");

    let by_role = run_cli(&["find", "--role", "listitem", "--json", "--socket", &socket]);
    assert!(by_role.status.success(), "stderr: {}", stderr_of(&by_role));
    let by_role_value: Value = serde_json::from_str(&stdout_of(&by_role)).expect("find json");
    assert_eq!(by_role_value["matches"].as_array().unwrap().len(), 2);

    let unknown_role = run_cli(&["find", "--role", "bogus", "--json", "--socket", &socket]);
    assert!(!unknown_role.status.success());
    let value: Value = serde_json::from_str(&stdout_of(&unknown_role)).expect("error json");
    assert_envelope(&value, "malformed_request");

    let no_query = run_cli(&["find", "--json", "--socket", &socket]);
    assert!(!no_query.status.success());
    let value: Value = serde_json::from_str(&stdout_of(&no_query)).expect("error json");
    assert_envelope(&value, "malformed_request");
}
