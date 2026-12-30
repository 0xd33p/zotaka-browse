use serde_json::json;

use crate::support::mcp::StdioClient;
use crate::support::{DaemonGuard, FixtureServer, find_ref, open_json};
use crate::{cli_act, cli_act_error, normalize_sessions};

#[test]
fn act_batch_and_stale_ref_match_cli_on_twin_sessions() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();

    let session_a = open_json(&socket, &server.url("/actions-form.html"));
    let session_b = open_json(&socket, &server.url("/actions-form.html"));
    assert_eq!(session_a["snapshot"], session_b["snapshot"]);
    let session_a_id = session_a["session"].as_str().expect("session a").to_owned();
    let session_b_id = session_b["session"].as_str().expect("session b").to_owned();
    assert_ne!(session_a_id, session_b_id);
    let snapshot = session_a["snapshot"].as_str().expect("snapshot");
    let first = find_ref(snapshot, "textbox", "First name");
    let email = find_ref(snapshot, "textbox", "Email");
    let newsletter = find_ref(snapshot, "checkbox", "Newsletter");
    let save = find_ref(snapshot, "button", "Save");

    let ops = json!([
        { "op": "type", "ref": first, "args": { "text": "Ada" } },
        { "op": "type", "ref": email, "args": { "text": "ada@example.com" } },
        { "op": "check", "ref": newsletter },
        { "op": "click", "ref": save }
    ]);
    let cli_result = cli_act(&socket, &session_a_id, &ops);
    let mut client_b = StdioClient::spawn(&socket, &["--session", &session_b_id], &[]);
    client_b.initialize();
    let mcp_result = client_b.tool_result("browser_act", json!({ "ops": ops }));
    assert_eq!(mcp_result["isError"], false, "{mcp_result}");
    let mcp_structured = &mcp_result["structuredContent"];
    assert_eq!(mcp_structured["session"], session_b_id);
    assert_eq!(cli_result["session"], session_a_id);
    let mut cli_normalized = cli_result.clone();
    let mut mcp_normalized = mcp_structured.clone();
    normalize_sessions(&mut cli_normalized);
    normalize_sessions(&mut mcp_normalized);
    assert_eq!(cli_normalized, mcp_normalized);
    assert_eq!(mcp_structured["title"], "Actions Result");
    assert_eq!(mcp_structured["generation"], 2);
    assert_eq!(mcp_structured["settled"], true);
    let url = mcp_structured["url"].as_str().expect("url");
    assert!(url.contains("/actions-result?"), "{url}");
    assert!(url.contains("email=ada%40example.com"), "{url}");
    assert!(
        mcp_structured["delta"]["added"]
            .as_array()
            .is_some_and(|added| added
                .iter()
                .any(|line| line.as_str().is_some_and(|line| line.contains("first=Ada")))),
        "{mcp_structured}"
    );
    let status = client_b.wait_exit();
    assert!(status.success());

    let session_c = open_json(&socket, &server.url("/actions-form.html"));
    let session_d = open_json(&socket, &server.url("/actions-form.html"));
    let session_c_id = session_c["session"].as_str().expect("session c").to_owned();
    let session_d_id = session_d["session"].as_str().expect("session d").to_owned();
    let save_c = find_ref(
        session_c["snapshot"].as_str().expect("snapshot c"),
        "button",
        "Save",
    );
    let save_d = find_ref(
        session_d["snapshot"].as_str().expect("snapshot d"),
        "button",
        "Save",
    );
    let navigate = json!([
        { "op": "navigate", "args": { "url": server.url("/fixture.html") } }
    ]);
    let cli_navigate = cli_act(&socket, &session_c_id, &navigate);
    let mut client_d = StdioClient::spawn(&socket, &["--session", &session_d_id], &[]);
    client_d.initialize();
    let mcp_navigate = client_d.tool_result("browser_act", json!({ "ops": navigate }));
    assert_eq!(mcp_navigate["isError"], false, "{mcp_navigate}");
    let mut cli_nav_normalized = cli_navigate.clone();
    let mut mcp_nav_normalized = mcp_navigate["structuredContent"].clone();
    normalize_sessions(&mut cli_nav_normalized);
    normalize_sessions(&mut mcp_nav_normalized);
    assert_eq!(cli_nav_normalized, mcp_nav_normalized);
    assert_eq!(mcp_navigate["structuredContent"]["title"], "Zotaka Fixture");

    let stale_ops_c = json!([{ "op": "click", "ref": save_c }]);
    let cli_error = cli_act_error(&socket, &session_c_id, &stale_ops_c);
    assert_eq!(cli_error["code"], "stale_ref");
    let stale_ops_d = json!([{ "op": "click", "ref": save_d }]);
    let mcp_error = client_d.tool_result("browser_act", json!({ "ops": stale_ops_d }));
    assert_eq!(mcp_error["isError"], true, "{mcp_error}");
    let mcp_error_structured = &mcp_error["structuredContent"];
    assert_eq!(mcp_error_structured["code"], "stale_ref");
    assert_eq!(mcp_error_structured["generation"], 2);
    assert_eq!(mcp_error_structured["state"]["title"], "Zotaka Fixture");
    let mut cli_error_normalized = cli_error.clone();
    let mut mcp_error_normalized = mcp_error_structured.clone();
    normalize_sessions(&mut cli_error_normalized);
    normalize_sessions(&mut mcp_error_normalized);
    assert_eq!(cli_error_normalized, mcp_error_normalized);
    assert!(
        mcp_error["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.starts_with("stale_ref: ")),
        "{mcp_error}"
    );
    let status = client_d.wait_exit();
    assert!(status.success());
}
