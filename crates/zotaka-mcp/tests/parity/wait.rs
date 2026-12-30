use serde_json::{Value, json};

use crate::support::mcp::StdioClient;
use crate::support::{DaemonGuard, FixtureServer, cli_error_json, cli_json, open_json};

fn assert_wait_matches_cli(client: &mut StdioClient, cli_args: &[&str], arguments: Value) {
    let cli_value = cli_json(cli_args);
    let mcp_value = client.tool_result("browser_wait", arguments);
    assert_eq!(mcp_value["isError"], false, "{mcp_value}");
    assert_eq!(mcp_value["structuredContent"], cli_value);
    assert_eq!(mcp_value["structuredContent"]["settled"], true);
    assert!(
        mcp_value["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.starts_with('{')),
        "{mcp_value}"
    );
}

#[test]
fn wait_conditions_match_cli_on_fixture_page() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    open_json(&socket, &server.url("/fixture.html"));
    let mut client = StdioClient::spawn(&socket, &[], &[]);
    client.initialize();

    assert_wait_matches_cli(
        &mut client,
        &["wait", "--text", "Subscribe", "--json", "--socket", &socket],
        json!({ "text": "Subscribe" }),
    );
    assert_wait_matches_cli(
        &mut client,
        &[
            "wait",
            "--text-gone",
            "Absent text",
            "--json",
            "--socket",
            &socket,
        ],
        json!({ "textGone": "Absent text" }),
    );
    assert_wait_matches_cli(
        &mut client,
        &[
            "wait",
            "--state",
            "document.title === 'Zotaka Fixture'",
            "--json",
            "--socket",
            &socket,
        ],
        json!({ "state": "document.title === 'Zotaka Fixture'" }),
    );
    assert_wait_matches_cli(
        &mut client,
        &["wait", "--network-quiet", "--json", "--socket", &socket],
        json!({ "networkQuiet": true }),
    );

    let status = client.wait_exit();
    assert!(status.success());
}

#[test]
fn invalid_wait_arguments_return_typed_malformed_request_like_cli() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    open_json(&socket, &server.url("/fixture.html"));
    let mut client = StdioClient::spawn(&socket, &[], &[]);
    client.initialize();

    let cli_missing = cli_error_json(&["wait", "--json", "--socket", &socket]);
    assert_eq!(cli_missing["code"], "malformed_request");
    let mcp_missing = client.tool_result("browser_wait", json!({}));
    assert_eq!(mcp_missing["isError"], true, "{mcp_missing}");
    assert_eq!(mcp_missing["structuredContent"], cli_missing);
    assert!(
        mcp_missing["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.starts_with("malformed_request: ")),
        "{mcp_missing}"
    );

    let cli_zero = cli_error_json(&[
        "wait",
        "--state",
        "true",
        "--timeout-ms",
        "0",
        "--json",
        "--socket",
        &socket,
    ]);
    let mcp_zero = client.tool_result("browser_wait", json!({ "state": "true", "timeoutMs": 0 }));
    assert_eq!(mcp_zero["isError"], true, "{mcp_zero}");
    assert_eq!(mcp_zero["structuredContent"], cli_zero);

    let multiple = client.tool_result(
        "browser_wait",
        json!({ "selector": "h1", "text": "Subscribe" }),
    );
    assert_eq!(multiple["isError"], true, "{multiple}");
    assert_eq!(multiple["structuredContent"]["code"], "malformed_request");
    assert!(
        multiple["structuredContent"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("exactly one")),
        "{multiple}"
    );

    let false_quiet = client.tool_result("browser_wait", json!({ "networkQuiet": false }));
    assert_eq!(false_quiet["isError"], true, "{false_quiet}");
    assert_eq!(
        false_quiet["structuredContent"]["code"],
        "malformed_request"
    );

    let status = client.wait_exit();
    assert!(status.success());
}
