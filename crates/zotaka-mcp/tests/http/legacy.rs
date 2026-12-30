use serde_json::json;

use crate::support::{DaemonGuard, FixtureServer, cli_error_json, cli_json, open_json};
use crate::{
    TOOL_NAMES, legacy_headers, legacy_initialize, notify_initialized, support::mcp::HttpServer,
};

#[test]
fn http_legacy_handshake_lists_tools_and_routes_sessions_by_header() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let s1 = open_json(&socket, &server.url("/fixture.html"))["session"]
        .as_str()
        .expect("s1")
        .to_owned();
    let s2 = open_json(&socket, &server.url("/article.html"))["session"]
        .as_str()
        .expect("s2")
        .to_owned();
    let mcp = HttpServer::spawn(&socket, &[]);
    assert!(mcp.url().starts_with("http://127.0.0.1:"));
    assert!(mcp.url().ends_with("/mcp"));

    let bad_initialize = mcp.post_json(
        &[("MCP-Protocol-Version", "1999-01-01")],
        &crate::initialize_body(),
    );
    assert_eq!(bad_initialize.status, 400);
    assert_eq!(bad_initialize.json()["error"]["code"], -32602);

    let (mcp_session, init_body) = legacy_initialize(&mcp);
    assert_eq!(init_body["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(init_body["result"]["serverInfo"]["name"], "zotaka-browse");
    assert!(init_body["result"]["capabilities"]["tools"].is_object());
    notify_initialized(&mcp, &mcp_session);

    let listed = mcp.post_json(
        &legacy_headers(&mcp_session, Some(&s1)),
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} }),
    );
    assert_eq!(listed.status, 200, "body: {}", listed.body);
    let listed_body = listed.json();
    let names: Vec<String> = listed_body["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|tool| tool["name"].as_str().expect("name").to_owned())
        .collect();
    assert_eq!(names, TOOL_NAMES.to_vec());

    let call_body = json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "browser_snapshot", "arguments": {} } });
    let from_s1 = mcp.post_json(&legacy_headers(&mcp_session, Some(&s1)), &call_body);
    assert_eq!(from_s1.status, 200, "body: {}", from_s1.body);
    let from_s1_body = from_s1.json();
    assert_eq!(from_s1_body["result"]["isError"], false);
    let cli_s1 = cli_json(&["snapshot", "--json", "--session", &s1, "--socket", &socket]);
    assert_eq!(from_s1_body["result"]["structuredContent"], cli_s1);
    assert_eq!(cli_s1["title"], "Zotaka Fixture");

    let from_s2 = mcp.post_json(&legacy_headers(&mcp_session, Some(&s2)), &call_body);
    assert_eq!(from_s2.status, 200, "body: {}", from_s2.body);
    let from_s2_body = from_s2.json();
    assert_eq!(from_s2_body["result"]["structuredContent"]["session"], s2);
    assert_eq!(
        from_s2_body["result"]["structuredContent"]["title"],
        "Article Fixture"
    );
    let cli_s2 = cli_json(&["snapshot", "--json", "--session", &s2, "--socket", &socket]);
    assert_eq!(from_s2_body["result"]["structuredContent"], cli_s2);

    let fallback = mcp.post_json(&legacy_headers(&mcp_session, None), &call_body);
    assert_eq!(
        fallback.json()["result"]["structuredContent"]["title"],
        "Article Fixture"
    );

    let ghost = mcp.post_json(&legacy_headers(&mcp_session, Some("ghost")), &call_body);
    let ghost_body = ghost.json();
    assert_eq!(ghost_body["result"]["isError"], true);
    assert_eq!(
        ghost_body["result"]["structuredContent"]["code"],
        "not_found"
    );
    assert_eq!(
        ghost_body["result"]["structuredContent"]["session"],
        "ghost"
    );

    let unknown_method = mcp.post_json(
        &legacy_headers(&mcp_session, Some(&s1)),
        &json!({ "jsonrpc": "2.0", "id": 4, "method": "resources/list", "params": {} }),
    );
    assert_eq!(unknown_method.status, 200);
    assert_eq!(unknown_method.json()["error"]["code"], -32601);

    let unknown_mcp_session = mcp.post_json(
        &[
            ("Mcp-Session-Id", "not-a-session"),
            ("MCP-Protocol-Version", "2025-11-25"),
        ],
        &call_body,
    );
    assert_eq!(unknown_mcp_session.status, 404);

    let bad_origin = mcp.post_json(
        &[
            ("Origin", "http://evil.example"),
            ("Mcp-Session-Id", &mcp_session),
        ],
        &call_body,
    );
    assert_eq!(bad_origin.status, 403);
    let loopback_origin = mcp.post_json(
        &[
            ("Origin", "http://127.0.0.1:3000"),
            ("Mcp-Session-Id", &mcp_session),
            ("X-Zotaka-Session", &s1),
            ("MCP-Protocol-Version", "2025-11-25"),
        ],
        &call_body,
    );
    assert_eq!(
        loopback_origin.status, 200,
        "body: {}",
        loopback_origin.body
    );

    let get = mcp.request("GET", "/mcp", &[], None);
    assert_eq!(get.status, 405);
    assert!(
        get.header("allow")
            .is_some_and(|allow| allow.contains("POST"))
    );
    let deleted = mcp.request(
        "DELETE",
        "/mcp",
        &[
            ("Mcp-Session-Id", &mcp_session),
            ("MCP-Protocol-Version", "2025-11-25"),
        ],
        None,
    );
    assert_eq!(deleted.status, 200);
    let after_delete = mcp.post_json(&legacy_headers(&mcp_session, Some(&s1)), &call_body);
    assert_eq!(after_delete.status, 404);
}

#[test]
fn http_session_flag_fallback_and_missing_session_error_match_cli() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let s1 = open_json(&socket, &server.url("/fixture.html"))["session"]
        .as_str()
        .expect("s1")
        .to_owned();
    let s2 = open_json(&socket, &server.url("/article.html"))["session"]
        .as_str()
        .expect("s2")
        .to_owned();
    let call_body = json!({ "jsonrpc": "2.0", "id": 20, "method": "tools/call", "params": { "name": "browser_snapshot", "arguments": {} } });

    let flagged = HttpServer::spawn(&socket, &["--session", &s1]);
    let (mcp_session, _) = legacy_initialize(&flagged);
    notify_initialized(&flagged, &mcp_session);
    let fallback = flagged.post_json(&legacy_headers(&mcp_session, None), &call_body);
    assert_eq!(
        fallback.json()["result"]["structuredContent"]["title"],
        "Zotaka Fixture"
    );
    let override_header = flagged.post_json(&legacy_headers(&mcp_session, Some(&s2)), &call_body);
    assert_eq!(
        override_header.json()["result"]["structuredContent"]["title"],
        "Article Fixture"
    );

    let last_session = guard
        .socket_path()
        .parent()
        .expect("socket parent")
        .join("last-session");
    std::fs::remove_file(&last_session).expect("remove last-session file");

    let unconfigured = HttpServer::spawn(&socket, &[]);
    let (second_session, _) = legacy_initialize(&unconfigured);
    notify_initialized(&unconfigured, &second_session);
    let missing = unconfigured.post_json(&legacy_headers(&second_session, None), &call_body);
    assert_eq!(missing.status, 200, "body: {}", missing.body);
    let missing_body = missing.json();
    assert_eq!(missing_body["result"]["isError"], true);
    assert_eq!(
        missing_body["result"]["structuredContent"]["code"],
        "not_found"
    );
    let cli_error = cli_error_json(&["snapshot", "--json", "--socket", &socket]);
    assert_eq!(missing_body["result"]["structuredContent"], cli_error);
}
