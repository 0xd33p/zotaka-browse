use serde_json::{Value, json};

use crate::support::DaemonGuard;
use crate::support::mcp::StdioClient;
use crate::{TOOL_NAMES, modern_meta, modern_params, tool_names};

#[test]
fn stdio_negotiates_versions_and_handles_malformed_messages() {
    let guard = DaemonGuard::empty();
    let socket = guard.socket_arg();

    let mut client = StdioClient::spawn(&socket, &[], &[]);
    let before_init = client.request("tools/list", json!({}));
    assert_eq!(before_init["error"]["code"], -32602);
    assert!(
        before_init["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("not initialized")),
        "{before_init}"
    );
    let early_ping = client.request_without_params("ping");
    assert_eq!(early_ping["result"], json!({}));

    let older = client.request(
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "test-host", "version": "1.0.0" }
        }),
    );
    assert_eq!(older["result"]["protocolVersion"], "2025-06-18");
    client.notify("notifications/initialized", None);

    let unknown = client.request_without_params("resources/list");
    assert_eq!(unknown["error"]["code"], -32601);

    client.notify("notifications/unknown", Some(json!({})));
    let pong = client.request_without_params("ping");
    assert_eq!(pong["result"], json!({}));

    client.send_raw("{not json");
    let parse_error = client.read_message();
    assert_eq!(parse_error["error"]["code"], -32700);
    assert_eq!(parse_error["id"], Value::Null);

    client.send_raw(r#"{"jsonrpc":"1.0","id":9,"method":"ping"}"#);
    let invalid_version = client.read_message();
    assert_eq!(invalid_version["error"]["code"], -32600);

    client.send_raw("[1,2,3]");
    let batch = client.read_message();
    assert_eq!(batch["error"]["code"], -32600);

    client.send_raw(r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#);
    let null_id = client.read_message();
    assert_eq!(null_id["error"]["code"], -32600);
    assert_eq!(null_id["id"], Value::Null);

    let status = client.wait_exit();
    assert!(status.success());

    let mut fallback = StdioClient::spawn(&socket, &[], &[]);
    let missing_version = fallback.request("initialize", json!({ "capabilities": {} }));
    assert_eq!(missing_version["error"]["code"], -32602);
    let unknown_version = fallback.request(
        "initialize",
        json!({ "protocolVersion": "2024-11-05", "capabilities": {} }),
    );
    assert_eq!(unknown_version["result"]["protocolVersion"], "2025-11-25");
    let status = fallback.wait_exit();
    assert!(status.success());
}

#[test]
fn stdio_supports_modern_2026_protocol_without_handshake() {
    let guard = DaemonGuard::empty();
    let socket = guard.socket_arg();
    let mut client = StdioClient::spawn(&socket, &[], &[]);

    let discover = client.request("server/discover", modern_params(modern_meta("2026-07-28")));
    assert!(discover.get("error").is_none(), "{discover}");
    let result = &discover["result"];
    assert_eq!(result["resultType"], "complete");
    assert_eq!(result["supportedVersions"], json!(["2026-07-28"]));
    assert!(result["capabilities"]["tools"].is_object());
    assert_eq!(
        result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "zotaka-browse"
    );

    let listed = client.request("tools/list", modern_params(modern_meta("2026-07-28")));
    assert_eq!(listed["result"]["resultType"], "complete");
    assert_eq!(
        tool_names(listed["result"]["tools"].as_array().expect("tools")),
        TOOL_NAMES.to_vec()
    );

    let ping = client.request("ping", modern_params(modern_meta("2026-07-28")));
    assert_eq!(ping["result"]["resultType"], "complete");

    let unsupported = client.request("tools/list", modern_params(modern_meta("2025-11-25")));
    assert_eq!(unsupported["error"]["code"], -32022, "{unsupported}");
    assert_eq!(
        unsupported["error"]["data"]["supported"],
        json!(["2026-07-28"])
    );
    assert_eq!(unsupported["error"]["data"]["requested"], "2025-11-25");

    let missing_capabilities = client.request(
        "tools/list",
        modern_params(json!({ "io.modelcontextprotocol/protocolVersion": "2026-07-28" })),
    );
    assert_eq!(missing_capabilities["error"]["code"], -32602);
    assert!(
        missing_capabilities["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("clientCapabilities")),
        "{missing_capabilities}"
    );

    let status = client.wait_exit();
    assert!(status.success());
}
