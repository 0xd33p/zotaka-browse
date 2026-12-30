use serde_json::json;

use crate::support::mcp::StdioClient;
use crate::support::{DaemonGuard, FixtureServer, cli_json, find_ref, open_json};

#[test]
fn stdio_tool_errors_are_typed_and_daemon_down_recovers() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let opened = open_json(&socket, &server.url("/actions-form.html"));
    let session = opened["session"].as_str().expect("session").to_owned();
    let snapshot = opened["snapshot"].as_str().expect("snapshot");
    let save_ref = find_ref(snapshot, "button", "Save");

    let mut client = StdioClient::spawn(&socket, &[], &[]);
    client.initialize();

    let unknown_tool = client.call_tool("browser_nope", json!({}));
    assert_eq!(unknown_tool["error"]["code"], -32602);
    assert!(
        unknown_tool["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("Unknown tool: browser_nope")),
        "{unknown_tool}"
    );

    let invalid_cases = [
        ("browser_act", json!({}), "missing required argument: ops"),
        (
            "browser_act",
            json!({ "ops": "nope" }),
            "ops must be an array",
        ),
        (
            "browser_snapshot",
            json!({ "bogus": true }),
            "unknown argument: bogus",
        ),
        (
            "browser_read",
            json!({ "extract": "schema" }),
            "extract must be",
        ),
        (
            "browser_wait",
            json!({ "timeoutMs": "fast" }),
            "timeoutMs must be a non-negative integer",
        ),
        (
            "browser_screenshot",
            json!({ "annotate": "yes" }),
            "annotate must be a boolean",
        ),
    ];
    for (tool, arguments, expected) in invalid_cases {
        let response = client.call_tool(tool, arguments);
        assert_eq!(response["error"]["code"], -32602, "{tool}: {response}");
        let message = response["error"]["message"].as_str().unwrap_or("");
        assert!(message.contains(expected), "{tool}: {message}");
    }
    let non_object = client.request(
        "tools/call",
        json!({ "name": "browser_snapshot", "arguments": "x" }),
    );
    assert_eq!(non_object["error"]["code"], -32602);

    let navigate = json!({
        "ops": [{ "op": "navigate", "args": { "url": server.url("/fixture.html") } }]
    });
    let moved = client.tool_result("browser_act", navigate);
    assert_eq!(moved["isError"], false, "{moved}");
    assert_eq!(moved["structuredContent"]["generation"], 2);

    let stale = client.tool_result(
        "browser_act",
        json!({ "ops": [{ "op": "click", "ref": save_ref }] }),
    );
    assert_eq!(stale["isError"], true, "{stale}");
    assert_eq!(stale["structuredContent"]["code"], "stale_ref");
    assert_eq!(stale["structuredContent"]["session"], session);
    assert_eq!(stale["structuredContent"]["generation"], 2);
    assert_eq!(stale["structuredContent"]["retryable"], false);
    assert_eq!(
        stale["structuredContent"]["state"]["title"],
        "Zotaka Fixture"
    );
    assert!(
        stale["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.starts_with("stale_ref: ")),
        "{stale}"
    );

    let mut ghost = StdioClient::spawn(&socket, &["--session", "ghost"], &[]);
    ghost.initialize();
    let unknown_session = ghost.tool_result("browser_snapshot", json!({}));
    assert_eq!(unknown_session["isError"], true);
    assert_eq!(unknown_session["structuredContent"]["code"], "not_found");
    assert_eq!(unknown_session["structuredContent"]["session"], "ghost");
    let status = ghost.wait_exit();
    assert!(status.success());

    let status = client.wait_exit();
    assert!(status.success());

    let empty = DaemonGuard::empty();
    let empty_socket = empty.socket_arg();
    let mut no_daemon = StdioClient::spawn(&empty_socket, &["--session", "s1"], &[]);
    no_daemon.initialize();
    let unavailable = no_daemon.tool_result("browser_snapshot", json!({}));
    assert_eq!(unavailable["isError"], true, "{unavailable}");
    assert_eq!(
        unavailable["structuredContent"]["code"],
        "daemon_unavailable"
    );
    assert_eq!(unavailable["structuredContent"]["retryable"], true);
    assert!(
        unavailable["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.starts_with("daemon_unavailable: ")),
        "{unavailable}"
    );
    let pong = no_daemon.request_without_params("ping");
    assert_eq!(pong["result"], json!({}));

    let opened_via_cli = open_json(&empty_socket, &server.url("/fixture.html"));
    assert_eq!(opened_via_cli["session"], "s1");
    let recovered = no_daemon.tool_result("browser_snapshot", json!({}));
    assert_eq!(recovered["isError"], false, "{recovered}");
    assert_eq!(recovered["structuredContent"]["title"], "Zotaka Fixture");
    assert_eq!(recovered["structuredContent"]["session"], "s1");
    let status = no_daemon.wait_exit();
    assert!(status.success());
}

#[test]
fn stdio_browser_act_navigate_opens_session_and_records_last_session() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let mut client = StdioClient::spawn(&socket, &[], &[]);
    client.initialize();

    let acted = client.tool_result(
        "browser_act",
        json!({
            "ops": [
                { "op": "navigate", "args": { "url": server.url("/fixture.html") } }
            ]
        }),
    );
    assert_eq!(acted["isError"], false, "{acted}");
    assert_eq!(acted["structuredContent"]["session"], "s1");
    assert_eq!(acted["structuredContent"]["title"], "Zotaka Fixture");
    assert_eq!(acted["structuredContent"]["generation"], 1);
    assert_eq!(
        acted["structuredContent"]["url"],
        server.url("/fixture.html")
    );

    let last_session_path = guard
        .socket_path()
        .parent()
        .expect("socket parent")
        .join("last-session");
    assert_eq!(
        std::fs::read_to_string(&last_session_path).expect("last-session file"),
        "s1\n"
    );

    let snapshot = client.tool_result("browser_snapshot", json!({}));
    assert_eq!(snapshot["isError"], false, "{snapshot}");
    assert_eq!(snapshot["structuredContent"]["session"], "s1");
    assert_eq!(snapshot["structuredContent"]["title"], "Zotaka Fixture");
    let cli_snapshot = cli_json(&["snapshot", "--json", "--socket", &socket]);
    assert_eq!(snapshot["structuredContent"], cli_snapshot);
    let status = client.wait_exit();
    assert!(status.success());
}
