#[path = "../support/mod.rs"]
mod support;

mod handshake;
mod schema;
mod selector;
mod tools;
mod wire;

use serde_json::{Value, json};

const TOOL_NAMES: [&str; 6] = [
    "browser_snapshot",
    "browser_act",
    "browser_wait",
    "browser_read",
    "browser_screenshot",
    "browser_find",
];

fn tool_names(tools: &[Value]) -> Vec<String> {
    tools
        .iter()
        .map(|tool| tool["name"].as_str().expect("tool name").to_owned())
        .collect()
}

fn modern_params(meta: Value) -> Value {
    json!({ "_meta": meta })
}

fn modern_meta(version: &str) -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": version,
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": { "name": "test-host", "version": "1.0.0" }
    })
}
