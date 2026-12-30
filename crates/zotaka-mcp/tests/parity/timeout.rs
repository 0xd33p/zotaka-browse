use serde_json::json;

use crate::normalize_sessions;
use crate::support::mcp::StdioClient;
use crate::support::{DaemonGuard, FixtureServer, cli_error_json, open_json};

#[test]
fn wait_timeout_matches_cli_on_twin_sessions() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();

    let session_e = open_json(&socket, &server.url("/wait-network.html"));
    let session_f = open_json(&socket, &server.url("/wait-network.html"));
    let session_e_id = session_e["session"].as_str().expect("session e").to_owned();
    let session_f_id = session_f["session"].as_str().expect("session f").to_owned();

    let cli_error = cli_error_json(&[
        "wait",
        "--text",
        "Loaded true",
        "--timeout-ms",
        "500",
        "--json",
        "--session",
        &session_e_id,
        "--socket",
        &socket,
    ]);
    assert_eq!(cli_error["code"], "timeout");
    assert!(
        cli_error["pendingRequests"]
            .as_array()
            .is_some_and(|pending| pending
                .iter()
                .any(|url| url.as_str().is_some_and(|url| url.ends_with("/very-slow")))),
        "{cli_error}"
    );

    let mut client = StdioClient::spawn(&socket, &["--session", &session_f_id], &[]);
    client.initialize();
    let mcp_result = client.tool_result(
        "browser_wait",
        json!({ "text": "Loaded true", "timeoutMs": 500 }),
    );
    assert_eq!(mcp_result["isError"], true, "{mcp_result}");
    let structured = &mcp_result["structuredContent"];
    assert_eq!(structured["code"], "timeout");
    assert_eq!(structured["retryable"], true);
    assert_eq!(structured["session"], session_f_id);
    assert!(
        structured["pendingRequests"]
            .as_array()
            .is_some_and(|pending| pending
                .iter()
                .any(|url| url.as_str().is_some_and(|url| url.ends_with("/very-slow")))),
        "{structured}"
    );
    let mut cli_normalized = cli_error.clone();
    let mut mcp_normalized = structured.clone();
    normalize_sessions(&mut cli_normalized);
    normalize_sessions(&mut mcp_normalized);
    assert_eq!(cli_normalized, mcp_normalized);
    assert!(
        mcp_result["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.starts_with("timeout: ")),
        "{mcp_result}"
    );
    let status = client.wait_exit();
    assert!(status.success());
}
