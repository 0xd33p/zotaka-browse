use serde_json::{Value, json};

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

fn assert_envelope(value: &Value, expected_code: &str) {
    assert_eq!(value["code"], expected_code, "{value}");
    assert!(
        value["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty()),
        "{value}"
    );
    assert!(value["retryable"].is_boolean(), "{value}");
    assert!(value.get("session").is_some(), "{value}");
    assert!(value.get("generation").is_some(), "{value}");
}

fn open_json(socket: &str, url: &str) -> Value {
    let opened = run_cli(&["open", url, "--json", "--socket", socket]);
    assert!(opened.status.success(), "stderr: {}", stderr_of(&opened));
    serde_json::from_str(&stdout_of(&opened)).expect("open json")
}

#[test]
fn wait_cli_resolves_conditions_and_times_out_with_pending_requests() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let opened = open_json(&socket, &server.url("/wait.html"));
    let session = opened["session"].as_str().expect("session").to_owned();

    let waited = run_cli(&[
        "wait",
        "--selector",
        "#late",
        "--timeout-ms",
        "3000",
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(
        waited.status.success(),
        "stdout: {} stderr: {}",
        stdout_of(&waited),
        stderr_of(&waited)
    );
    let value: Value = serde_json::from_str(&stdout_of(&waited)).expect("wait json");
    assert_eq!(value["session"], session);
    assert_eq!(value["settled"], true);
    assert!(value["pendingRequests"].as_array().unwrap().is_empty());
    assert!(value["pageErrors"].as_array().unwrap().is_empty());
    assert!(value["revision"].as_u64().is_some());

    let human = run_cli(&["wait", "--network-quiet", "--json", "--socket", &socket]);
    assert!(human.status.success(), "stderr: {}", stderr_of(&human));
    let human_text = run_cli(&["wait", "--network-quiet", "--socket", &socket]);
    assert!(
        human_text.status.success(),
        "stderr: {}",
        stderr_of(&human_text)
    );
    assert!(stdout_of(&human_text).contains("settled: true"));

    let timeout_page = open_json(&socket, &server.url("/wait-network.html"));
    let timeout_session = timeout_page["session"]
        .as_str()
        .expect("session")
        .to_owned();
    let timed_out = run_cli(&[
        "wait",
        "--text",
        "Loaded true",
        "--timeout-ms",
        "500",
        "--json",
        "--session",
        &timeout_session,
        "--socket",
        &socket,
    ]);
    assert!(!timed_out.status.success());
    assert_eq!(timed_out.status.code(), Some(1));
    let error: Value = serde_json::from_str(&stdout_of(&timed_out)).expect("timeout json");
    assert_envelope(&error, "timeout");
    assert_eq!(error["retryable"], true);
    assert_eq!(error["session"], timeout_session);
    let pending = error["pendingRequests"]
        .as_array()
        .expect("pendingRequests");
    assert!(
        pending
            .iter()
            .any(|url| url.as_str().is_some_and(|url| url.ends_with("/very-slow"))),
        "{error}"
    );
    assert!(stderr_of(&timed_out).contains("timeout"));

    let recovered = run_cli(&[
        "wait",
        "--network-quiet",
        "--timeout-ms",
        "2000",
        "--json",
        "--session",
        &timeout_session,
        "--socket",
        &socket,
    ]);
    assert!(
        recovered.status.success(),
        "stdout: {} stderr: {}",
        stdout_of(&recovered),
        stderr_of(&recovered)
    );

    let missing_condition =
        run_cli(&["wait", "--json", "--session", &session, "--socket", &socket]);
    assert!(!missing_condition.status.success());
    let value: Value = serde_json::from_str(&stdout_of(&missing_condition)).expect("error json");
    assert_envelope(&value, "malformed_request");
}

#[test]
fn observe_read_and_find_cli_emit_typed_results_and_error_envelopes() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();

    let opened = open_json(&socket, &server.url("/observe.html"));
    let session = opened["session"].as_str().expect("session").to_owned();
    let base = opened["revision"].as_u64().expect("revision");
    let go = find_ref(
        opened["snapshot"].as_str().expect("snapshot"),
        "button",
        "Go",
    );
    let batch = json!([{ "op": "click", "ref": go }]).to_string();
    let acted = run_cli(&["act", &batch, "--json", "--socket", &socket]);
    assert!(acted.status.success(), "stderr: {}", stderr_of(&acted));
    let act_value: Value = serde_json::from_str(&stdout_of(&acted)).expect("act json");
    let revision = act_value["revision"].as_u64().expect("revision");
    assert!(revision > base);

    let observed = run_cli(&[
        "observe",
        "--since",
        &base.to_string(),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(
        observed.status.success(),
        "stderr: {}",
        stderr_of(&observed)
    );
    let observe_value: Value = serde_json::from_str(&stdout_of(&observed)).expect("observe json");
    assert_eq!(observe_value["session"], session);
    assert_eq!(observe_value["revision"], revision);
    assert_eq!(observe_value["since"], base);
    let events = observe_value["events"].as_array().expect("events");
    for kind in ["action", "console", "network"] {
        assert!(
            events.iter().any(|event| event["type"] == kind),
            "missing {kind}: {events:?}"
        );
    }
    let delta = observe_value["delta"].as_object().expect("delta");
    assert!(
        delta["changed"]
            .as_array()
            .is_some_and(|changed| !changed.is_empty()),
        "{observe_value}"
    );

    let empty = run_cli(&[
        "observe",
        "--since",
        &revision.to_string(),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(empty.status.success(), "stderr: {}", stderr_of(&empty));
    let empty_value: Value = serde_json::from_str(&stdout_of(&empty)).expect("observe json");
    assert!(empty_value["events"].as_array().unwrap().is_empty());
    assert!(empty_value["delta"]["added"].as_array().unwrap().is_empty());
    assert!(
        empty_value["delta"]["changed"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let human_observe = run_cli(&["observe", "--since", &base.to_string(), "--socket", &socket]);
    assert!(
        human_observe.status.success(),
        "stderr: {}",
        stderr_of(&human_observe)
    );
    assert!(stdout_of(&human_observe).contains("events: "));

    let missing_since = run_cli(&["observe", "--json", "--socket", &socket]);
    assert!(!missing_since.status.success());
    let value: Value = serde_json::from_str(&stdout_of(&missing_since)).expect("error json");
    assert_envelope(&value, "malformed_request");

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

#[test]
fn console_network_and_download_cli_emit_typed_output() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();

    let opened = open_json(&socket, &server.url("/diagnostics.html"));
    let session = opened["session"].as_str().expect("session").to_owned();

    let console_output = run_cli(&["console", "--json", "--socket", &socket]);
    assert!(
        console_output.status.success(),
        "stderr: {}",
        stderr_of(&console_output)
    );
    let console_value: Value =
        serde_json::from_str(&stdout_of(&console_output)).expect("console json");
    assert_eq!(console_value["session"], session);
    let messages = console_value["messages"].as_array().expect("messages");
    assert_eq!(messages.len(), 4);
    assert_eq!(messages[0]["level"], "log");
    assert_eq!(messages[0]["message"], "log-entry");
    assert!(messages[0]["id"].is_u64());
    assert!(messages[0]["atMs"].is_u64());

    let human_console = run_cli(&["console", "--socket", &socket]);
    assert!(human_console.status.success());
    let console_text = stdout_of(&human_console);
    assert!(console_text.contains("#1 log log-entry"), "{console_text}");

    let network_output = run_cli(&["network", "--json", "--socket", &socket]);
    assert!(
        network_output.status.success(),
        "stderr: {}",
        stderr_of(&network_output)
    );
    let network_value: Value =
        serde_json::from_str(&stdout_of(&network_output)).expect("network json");
    assert_eq!(network_value["session"], session);
    let requests = network_value["requests"].as_array().expect("requests");
    let slow = requests
        .iter()
        .find(|request| {
            request["url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/slow"))
        })
        .expect("slow request");
    assert_eq!(slow["kind"], "fetch");
    assert!(slow["durationMs"].as_u64().unwrap_or(0) >= 100);
    let human_network = run_cli(&["network", "--socket", &socket]);
    assert!(human_network.status.success());
    let network_text = stdout_of(&human_network);
    assert!(network_text.contains("GET"), "{network_text}");
    assert!(network_text.contains("/slow"), "{network_text}");

    let download_page = open_json(&socket, &server.url("/download.html"));
    let link = find_ref(
        download_page["snapshot"].as_str().expect("snapshot"),
        "link",
        "Download report",
    );
    let batch = json!([{ "op": "click", "ref": link }]).to_string();
    let acted = run_cli(&["act", &batch, "--json", "--socket", &socket]);
    assert!(acted.status.success(), "stderr: {}", stderr_of(&acted));
    let download_output = run_cli(&["download", "--json", "--socket", &socket]);
    assert!(
        download_output.status.success(),
        "stderr: {}",
        stderr_of(&download_output)
    );
    let download_value: Value =
        serde_json::from_str(&stdout_of(&download_output)).expect("download json");
    assert_eq!(download_value["session"], download_page["session"]);
    let downloads = download_value["downloads"].as_array().expect("downloads");
    assert_eq!(downloads.len(), 1, "{download_value}");
    assert_eq!(downloads[0]["filename"], "report.txt");
    assert_eq!(downloads[0]["url"], server.url("/download"));
    assert_eq!(downloads[0]["id"], 1);
    assert!(downloads[0]["bytes"].is_u64());
    assert!(downloads[0]["startedMs"].is_u64());
    assert!(downloads[0]["durationMs"].is_u64());
    let human_download = run_cli(&["download", "--socket", &socket]);
    assert!(human_download.status.success());
    assert!(stdout_of(&human_download).contains("report.txt"));

    let unknown = run_cli(&[
        "console",
        "--session",
        "s999",
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(!unknown.status.success());
    let value: Value = serde_json::from_str(&stdout_of(&unknown)).expect("error json");
    assert_envelope(&value, "not_found");
    assert_eq!(value["session"], "s999");
}
