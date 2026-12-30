use serde_json::json;

use crate::support::mcp::StdioClient;
use crate::support::{DaemonGuard, FixtureServer, cli_json, open_json};
use crate::{TOOL_NAMES, tool_names};

#[test]
fn stdio_initialize_lists_five_tools_and_snapshots_session() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let opened = open_json(&socket, &server.url("/fixture.html"));
    let session = opened["session"].as_str().expect("session").to_owned();

    let mut client = StdioClient::spawn(&socket, &[], &[]);
    let init = client.initialize();
    assert_eq!(init["protocolVersion"], "2025-11-25");
    assert!(init["capabilities"]["tools"].is_object(), "{init}");
    assert_eq!(init["serverInfo"]["name"], "zotaka-browse");
    assert_eq!(init["serverInfo"]["version"], "0.1.0");
    assert!(init.get("resultType").is_none(), "{init}");
    assert!(init.get("_meta").is_none(), "{init}");

    let pong = client.request_without_params("ping");
    assert_eq!(pong["result"], json!({}));

    let tools = client.tools_list();
    assert_eq!(tool_names(&tools), TOOL_NAMES.to_vec());
    for tool in &tools {
        let name = tool["name"].as_str().expect("name");
        assert!(
            tool["description"]
                .as_str()
                .is_some_and(|description| !description.is_empty()),
            "{name}: {tool}"
        );
        assert_eq!(tool["inputSchema"]["type"], "object", "{name}");
        assert_eq!(tool["inputSchema"]["additionalProperties"], false, "{name}");
    }
    let snapshot_props = tools[0]["inputSchema"]["properties"]
        .as_object()
        .expect("snapshot properties");
    for key in [
        "interactive",
        "visible",
        "compact",
        "depth",
        "scope",
        "geometry",
        "maxTokens",
    ] {
        assert!(snapshot_props.contains_key(key), "missing {key}");
    }
    assert_eq!(snapshot_props["maxTokens"]["minimum"], json!(1));
    assert_eq!(tools[1]["inputSchema"]["required"], json!(["ops"]));
    let wait_props = tools[2]["inputSchema"]["properties"]
        .as_object()
        .expect("wait properties");
    for key in [
        "selector",
        "text",
        "textGone",
        "state",
        "networkQuiet",
        "timeoutMs",
    ] {
        assert!(wait_props.contains_key(key), "missing {key}");
    }
    assert_eq!(
        tools[3]["inputSchema"]["properties"]["extract"]["enum"],
        json!(["markdown", "text"])
    );
    let find_props = tools[4]["inputSchema"]["properties"]
        .as_object()
        .expect("find properties");
    for key in ["query", "role", "max", "context"] {
        assert!(find_props.contains_key(key), "missing {key}");
    }
    assert_eq!(
        tools[5]["inputSchema"]["properties"]["annotate"]["type"],
        "boolean"
    );

    let result = client.tool_result("browser_snapshot", json!({}));
    assert_eq!(result["isError"], false, "{result}");
    let cli_snapshot = cli_json(&["snapshot", "--json", "--socket", &socket]);
    assert_eq!(result["structuredContent"], cli_snapshot);
    assert_eq!(result["structuredContent"]["session"], session);
    assert_eq!(result["content"][0]["type"], "text");
    assert_eq!(
        result["content"][0]["text"],
        cli_snapshot["snapshot"].as_str().expect("snapshot text")
    );

    let scoped = client.tool_result(
        "browser_snapshot",
        json!({ "interactive": true, "depth": 2 }),
    );
    assert_eq!(scoped["isError"], false, "{scoped}");
    assert_eq!(scoped["structuredContent"]["session"], session);

    let status = client.wait_exit();
    assert!(status.success(), "{status}");
}
