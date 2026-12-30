use base64::Engine as _;
use serde_json::json;

use crate::support::mcp::HttpServer;
use crate::support::{DaemonGuard, FixtureServer, cli_json, open_json};
use crate::{TOOL_NAMES, modern_call_body, modern_discover_body, modern_headers, modern_meta};

#[test]
fn http_modern_2026_validates_headers_and_dispatches() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let s1 = open_json(&socket, &server.url("/fixture.html"))["session"]
        .as_str()
        .expect("s1")
        .to_owned();
    let mcp = HttpServer::spawn(&socket, &[]);

    let discover = mcp.post_json(
        &modern_headers("server/discover", None, Some(&s1)),
        &modern_discover_body(1),
    );
    assert_eq!(discover.status, 200, "body: {}", discover.body);
    assert!(discover.header("mcp-session-id").is_none());
    let discover_body = discover.json();
    let result = &discover_body["result"];
    assert_eq!(result["resultType"], "complete");
    assert_eq!(result["supportedVersions"], json!(["2026-07-28"]));
    assert!(result["capabilities"]["tools"].is_object());
    assert_eq!(
        result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "zotaka-browse"
    );

    let listed = mcp.post_json(
        &modern_headers("tools/list", None, Some(&s1)),
        &json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": { "_meta": modern_meta("2026-07-28") }
        }),
    );
    assert_eq!(listed.status, 200, "body: {}", listed.body);
    let listed_body = listed.json();
    assert_eq!(listed_body["result"]["resultType"], "complete");
    let names: Vec<&str> = listed_body["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|tool| tool["name"].as_str().expect("name"))
        .collect();
    assert_eq!(names, TOOL_NAMES.to_vec());

    let snapshot = mcp.post_json(
        &modern_headers("tools/call", Some("browser_snapshot"), Some(&s1)),
        &modern_call_body(3, "browser_snapshot", json!({})),
    );
    assert_eq!(snapshot.status, 200, "body: {}", snapshot.body);
    let snapshot_body = snapshot.json();
    assert_eq!(snapshot_body["result"]["resultType"], "complete");
    assert_eq!(snapshot_body["result"]["isError"], false);
    assert_eq!(
        snapshot_body["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "zotaka-browse"
    );
    let cli_snapshot = cli_json(&["snapshot", "--json", "--session", &s1, "--socket", &socket]);
    assert_eq!(snapshot_body["result"]["structuredContent"], cli_snapshot);

    let encoded_name = format!(
        "=?base64?{}?=",
        base64::engine::general_purpose::STANDARD.encode("browser_snapshot")
    );
    let encoded = mcp.post_json(
        &modern_headers("tools/call", Some(&encoded_name), Some(&s1)),
        &modern_call_body(4, "browser_snapshot", json!({})),
    );
    assert_eq!(encoded.status, 200, "body: {}", encoded.body);

    let missing_version = mcp.post_json(
        &[("Mcp-Method", "server/discover")],
        &modern_discover_body(5),
    );
    assert_eq!(missing_version.status, 400);
    assert_eq!(missing_version.json()["error"]["code"], -32020);

    let mismatch_version = mcp.post_json(
        &modern_headers("server/discover", None, Some(&s1)),
        &json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "server/discover",
            "params": { "_meta": modern_meta("2025-11-25") }
        }),
    );
    assert_eq!(mismatch_version.status, 400);
    assert_eq!(mismatch_version.json()["error"]["code"], -32020);

    let unsupported = mcp.post_json(
        &[
            ("MCP-Protocol-Version", "2025-11-25"),
            ("Mcp-Method", "server/discover"),
        ],
        &json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "server/discover",
            "params": { "_meta": modern_meta("2025-11-25") }
        }),
    );
    assert_eq!(unsupported.status, 400);
    let unsupported_body = unsupported.json();
    assert_eq!(unsupported_body["error"]["code"], -32022);
    assert_eq!(
        unsupported_body["error"]["data"]["supported"],
        json!(["2026-07-28"])
    );
    assert_eq!(unsupported_body["error"]["data"]["requested"], "2025-11-25");

    let missing_method = mcp.post_json(
        &[("MCP-Protocol-Version", "2026-07-28")],
        &modern_discover_body(8),
    );
    assert_eq!(missing_method.status, 400);
    assert_eq!(missing_method.json()["error"]["code"], -32020);

    let mismatch_method = mcp.post_json(
        &[
            ("MCP-Protocol-Version", "2026-07-28"),
            ("Mcp-Method", "tools/list"),
        ],
        &modern_discover_body(9),
    );
    assert_eq!(mismatch_method.status, 400);
    assert_eq!(mismatch_method.json()["error"]["code"], -32020);

    let missing_name = mcp.post_json(
        &modern_headers("tools/call", None, Some(&s1)),
        &modern_call_body(10, "browser_snapshot", json!({})),
    );
    assert_eq!(missing_name.status, 400);
    assert_eq!(missing_name.json()["error"]["code"], -32020);

    let mismatch_name = mcp.post_json(
        &modern_headers("tools/call", Some("browser_read"), Some(&s1)),
        &modern_call_body(11, "browser_snapshot", json!({})),
    );
    assert_eq!(mismatch_name.status, 400);
    assert_eq!(mismatch_name.json()["error"]["code"], -32020);

    let missing_meta = mcp.post_json(
        &modern_headers("tools/list", None, Some(&s1)),
        &json!({ "jsonrpc": "2.0", "id": 12, "method": "tools/list", "params": {} }),
    );
    assert_eq!(missing_meta.status, 400);
    assert_eq!(missing_meta.json()["error"]["code"], -32602);

    let missing_capabilities = mcp.post_json(
        &modern_headers("tools/list", None, Some(&s1)),
        &json!({
            "jsonrpc": "2.0",
            "id": 13,
            "method": "tools/list",
            "params": {
                "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-07-28" }
            }
        }),
    );
    assert_eq!(missing_capabilities.status, 400);
    assert_eq!(missing_capabilities.json()["error"]["code"], -32602);

    let unknown_method = mcp.post_json(
        &modern_headers("resources/list", None, Some(&s1)),
        &json!({
            "jsonrpc": "2.0",
            "id": 14,
            "method": "resources/list",
            "params": { "_meta": modern_meta("2026-07-28") }
        }),
    );
    assert_eq!(unknown_method.status, 404);
    assert_eq!(unknown_method.json()["error"]["code"], -32601);

    let unknown_tool = mcp.post_json(
        &modern_headers("tools/call", Some("browser_nope"), Some(&s1)),
        &modern_call_body(15, "browser_nope", json!({})),
    );
    assert_eq!(unknown_tool.status, 400);
    assert_eq!(unknown_tool.json()["error"]["code"], -32602);

    let ghost = mcp.post_json(
        &modern_headers("tools/call", Some("browser_snapshot"), Some("ghost")),
        &modern_call_body(16, "browser_snapshot", json!({})),
    );
    assert_eq!(ghost.status, 200, "body: {}", ghost.body);
    let ghost_body = ghost.json();
    assert_eq!(ghost_body["result"]["resultType"], "complete");
    assert_eq!(ghost_body["result"]["isError"], true);
    assert_eq!(
        ghost_body["result"]["structuredContent"]["code"],
        "not_found"
    );

    let get = mcp.request(
        "GET",
        "/mcp",
        &[("MCP-Protocol-Version", "2026-07-28")],
        None,
    );
    assert_eq!(get.status, 405);
    let delete = mcp.request(
        "DELETE",
        "/mcp",
        &[("MCP-Protocol-Version", "2026-07-28")],
        None,
    );
    assert_eq!(delete.status, 405);
}
