use serde_json::Value;

use crate::support::{DaemonGuard, FixtureServer, run_cli, stderr_of, stdout_of};

fn find_ref(snapshot: &str, role: &str, name: &str) -> String {
    for line in snapshot.lines() {
        let role_match =
            line.contains(&format!("- {role} ")) || line.contains(&format!("- {role} ["));
        if !role_match || !line.contains(name) {
            continue;
        }
        if let Some(start) = line.find("[ref=") {
            let rest = &line[start + 5..];
            if let Some(end) = rest.find(']') {
                return rest[..end].to_owned();
            }
        }
    }
    panic!("missing ref for {role} {name} in:\n{snapshot}");
}

#[test]
fn act_json_batch_fills_form_and_prints_typed_result() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let opened = run_cli(&[
        "open",
        &server.url("/actions-form.html"),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(opened.status.success(), "stderr: {}", stderr_of(&opened));
    let opened_value: Value = serde_json::from_str(&stdout_of(&opened)).expect("open json");
    let session = opened_value["session"]
        .as_str()
        .expect("session")
        .to_owned();
    let snapshot = opened_value["snapshot"].as_str().expect("snapshot");
    let first = find_ref(snapshot, "textbox", "First name");
    let email = find_ref(snapshot, "textbox", "Email");
    let newsletter = find_ref(snapshot, "checkbox", "Newsletter");
    let save = find_ref(snapshot, "button", "Save");
    let batch = serde_json::json!([
        { "op": "type", "ref": first, "args": { "text": "Ada" } },
        { "op": "type", "ref": email, "args": { "text": "ada@example.com" } },
        { "op": "check", "ref": newsletter },
        { "op": "click", "ref": save }
    ])
    .to_string();
    let acted = run_cli(&["act", &batch, "--json", "--socket", &socket]);
    assert!(
        acted.status.success(),
        "stdout: {} stderr: {}",
        stdout_of(&acted),
        stderr_of(&acted)
    );
    let result: Value = serde_json::from_str(&stdout_of(&acted)).expect("act json");
    assert_eq!(result["session"], session);
    assert_eq!(result["title"], "Actions Result");
    assert_eq!(result["generation"], 2);
    assert_eq!(result["settled"], true);
    assert!(result["pendingRequests"].as_array().unwrap().is_empty());
    assert!(result["pageErrors"].as_array().unwrap().is_empty());
    assert!(result["revision"].as_u64().unwrap() >= 2);
    let delta = result["delta"].as_object().expect("delta object");
    assert_eq!(delta["revision"], result["revision"]);
    assert!(delta["previousRevision"].is_number());
    let added = delta["added"].as_array().expect("delta added");
    assert!(!added.is_empty());
    assert!(
        added
            .iter()
            .any(|line| line.as_str().unwrap_or("").contains("first=Ada")),
        "{added:?}"
    );
    assert!(
        added
            .iter()
            .any(|line| line.as_str().unwrap_or("").contains("newsletter=on")),
        "{added:?}"
    );
    let url = result["url"].as_str().expect("url");
    assert!(url.contains("/actions-result?"), "{url}");
    assert!(url.contains("email=ada%40example.com"), "{url}");

    let reopened = run_cli(&[
        "open",
        &server.url("/actions-form.html"),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(
        reopened.status.success(),
        "stderr: {}",
        stderr_of(&reopened)
    );
    let reopened_value: Value = serde_json::from_str(&stdout_of(&reopened)).expect("open json");
    let reopened_session = reopened_value["session"].as_str().expect("session");
    let reopened_snapshot = reopened_value["snapshot"].as_str().expect("snapshot");
    let save_ref = find_ref(reopened_snapshot, "button", "Save");
    let batch_ops = serde_json::json!([{ "op": "click", "ref": save_ref }]).to_string();
    let human = run_cli(&[
        "act",
        "--ops",
        &batch_ops,
        "--session",
        reopened_session,
        "--socket",
        &socket,
    ]);
    assert!(
        human.status.success(),
        "stdout: {} stderr: {}",
        stdout_of(&human),
        stderr_of(&human)
    );
    let text = stdout_of(&human);
    assert!(text.contains("url: "), "{text}");
    assert!(text.contains("title: Actions Result"), "{text}");
    assert!(text.contains("settled: true"), "{text}");
    assert!(text.contains("delta: "), "{text}");
    assert!(text.contains("generation: 2"), "{text}");
}

#[test]
fn act_stale_ref_json_error_carries_generation_and_state() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let opened = run_cli(&[
        "open",
        &server.url("/actions-form.html"),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(opened.status.success(), "stderr: {}", stderr_of(&opened));
    let opened_value: Value = serde_json::from_str(&stdout_of(&opened)).expect("open json");
    let snapshot = opened_value["snapshot"].as_str().expect("snapshot");
    let save = find_ref(snapshot, "button", "Save");
    let navigate = serde_json::json!([
        { "op": "navigate", "args": { "url": server.url("/fixture.html") } }
    ])
    .to_string();
    let moved = run_cli(&["act", &navigate, "--json", "--socket", &socket]);
    assert!(moved.status.success(), "stderr: {}", stderr_of(&moved));
    let stale = serde_json::json!([{ "op": "click", "ref": save }]).to_string();
    let failed = run_cli(&["act", &stale, "--json", "--socket", &socket]);
    assert!(!failed.status.success());
    assert_eq!(failed.status.code(), Some(1));
    let value: Value = serde_json::from_str(&stdout_of(&failed)).expect("error json");
    assert_eq!(value["code"], "stale_ref");
    assert_eq!(value["generation"], 2);
    assert_eq!(value["retryable"], false);
    assert_eq!(value["state"]["title"], "Zotaka Fixture");
    assert_eq!(value["state"]["generation"], 2);
    assert_eq!(value["state"]["url"], server.url("/fixture.html"));
    assert!(value["state"]["revision"].as_u64().is_some());
    assert!(value["state"]["delta"].is_object());
    assert!(stderr_of(&failed).contains("stale_ref"));
}

#[test]
fn act_invalid_json_is_a_typed_error() {
    let guard = DaemonGuard::new();
    let output = run_cli(&[
        "act",
        "{not-json",
        "--json",
        "--socket",
        &guard.socket_arg(),
    ]);
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    let value: Value = serde_json::from_str(&stdout_of(&output)).expect("error json");
    assert_eq!(value["code"], "malformed_json");
    assert_eq!(value["retryable"], false);
    let not_batch = run_cli(&["act", "42", "--json", "--socket", &guard.socket_arg()]);
    assert!(!not_batch.status.success());
    let value: Value = serde_json::from_str(&stdout_of(&not_batch)).expect("error json");
    assert_eq!(value["code"], "malformed_request");
}
