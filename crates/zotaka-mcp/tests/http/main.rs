#[path = "../support/mod.rs"]
mod support;

mod legacy;
mod modern;
mod wire;

use serde_json::{Value, json};

use support::mcp::HttpServer;

const TOOL_NAMES: [&str; 6] = [
    "browser_snapshot",
    "browser_act",
    "browser_wait",
    "browser_read",
    "browser_screenshot",
    "browser_find",
];

fn initialize_body() -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": "test-host", "version": "1.0.0" }
        }
    })
}

fn legacy_initialize(server: &HttpServer) -> (String, Value) {
    let response = server.post_json(&[], &initialize_body());
    assert_eq!(response.status, 200, "body: {}", response.body);
    let session = response
        .header("mcp-session-id")
        .expect("Mcp-Session-Id header")
        .to_owned();
    assert!(!session.is_empty());
    (session, response.json())
}

fn notify_initialized(server: &HttpServer, session: &str) {
    let response = server.post_json(
        &[("Mcp-Session-Id", session)],
        &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    );
    assert_eq!(response.status, 202, "body: {}", response.body);
    assert!(response.body.is_empty());
}

fn legacy_headers<'a>(session: &'a str, browser: Option<&'a str>) -> Vec<(&'a str, &'a str)> {
    let mut headers = vec![
        ("Mcp-Session-Id", session),
        ("MCP-Protocol-Version", "2025-11-25"),
    ];
    if let Some(browser) = browser {
        headers.push(("X-Zotaka-Session", browser));
    }
    headers
}

fn modern_meta(version: &str) -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": version,
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": { "name": "test-host", "version": "1.0.0" }
    })
}

fn modern_headers<'a>(
    method: &'a str,
    name: Option<&'a str>,
    browser: Option<&'a str>,
) -> Vec<(&'a str, &'a str)> {
    let mut headers = vec![
        ("MCP-Protocol-Version", "2026-07-28"),
        ("Mcp-Method", method),
    ];
    if let Some(name) = name {
        headers.push(("Mcp-Name", name));
    }
    if let Some(browser) = browser {
        headers.push(("X-Zotaka-Session", browser));
    }
    headers
}

fn modern_discover_body(id: i64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "server/discover",
        "params": { "_meta": modern_meta("2026-07-28") }
    })
}

fn modern_call_body(id: i64, name: &str, arguments: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": {
            "name": name,
            "arguments": arguments,
            "_meta": modern_meta("2026-07-28")
        }
    })
}
