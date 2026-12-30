use serde_json::json;

use crate::support::mcp::StdioClient;
use crate::support::{DaemonGuard, FixtureServer, cli_json, find_ref, open_json};

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

#[test]
fn snapshot_read_wait_and_screenshot_match_cli_for_same_session() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let mut client = StdioClient::spawn(&socket, &[], &[]);
    client.initialize();

    open_json(&socket, &server.url("/article.html"));
    let cli_snapshot = cli_json(&["snapshot", "--json", "--socket", &socket]);
    let mcp_snapshot = client.tool_result("browser_snapshot", json!({}));
    assert_eq!(mcp_snapshot["isError"], false, "{mcp_snapshot}");
    assert_eq!(mcp_snapshot["structuredContent"], cli_snapshot);
    assert_eq!(
        mcp_snapshot["content"][0]["text"],
        cli_snapshot["snapshot"].as_str().expect("snapshot text")
    );

    let cli_read = cli_json(&["read", "--json", "--socket", &socket]);
    let mcp_read = client.tool_result("browser_read", json!({}));
    assert_eq!(mcp_read["isError"], false, "{mcp_read}");
    assert_eq!(mcp_read["structuredContent"], cli_read);
    assert_eq!(
        mcp_read["content"][0]["text"],
        cli_read["content"]
            .as_str()
            .expect("read content")
            .trim_end()
    );

    let cli_text_read = cli_json(&["read", "--extract", "text", "--json", "--socket", &socket]);
    let mcp_text_read = client.tool_result("browser_read", json!({ "extract": "text" }));
    assert_eq!(mcp_text_read["structuredContent"], cli_text_read);

    let geometry_snapshot = client.tool_result("browser_snapshot", json!({ "geometry": true }));
    assert_eq!(geometry_snapshot["isError"], false, "{geometry_snapshot}");
    let cli_geometry = cli_json(&["snapshot", "--geometry", "--json", "--socket", &socket]);
    assert_eq!(geometry_snapshot["structuredContent"], cli_geometry);

    let budgeted_snapshot = client.tool_result("browser_snapshot", json!({ "maxTokens": 50 }));
    assert_eq!(budgeted_snapshot["isError"], false, "{budgeted_snapshot}");
    assert_eq!(budgeted_snapshot["structuredContent"]["truncated"], true);
    let cli_budgeted = cli_json(&[
        "snapshot",
        "--max-tokens",
        "50",
        "--json",
        "--socket",
        &socket,
    ]);
    assert_eq!(budgeted_snapshot["structuredContent"], cli_budgeted);

    open_json(&socket, &server.url("/find.html"));
    let mcp_find = client.tool_result("browser_find", json!({ "query": "Save" }));
    assert_eq!(mcp_find["isError"], false, "{mcp_find}");
    let cli_find = cli_json(&["find", "Save", "--json", "--socket", &socket]);
    assert_eq!(mcp_find["structuredContent"], cli_find);
    let matches = mcp_find["structuredContent"]["matches"]
        .as_array()
        .expect("matches");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0]["role"], "button");
    assert_eq!(matches[0]["name"], "Save changes");
    assert!(
        mcp_find["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.contains("- button \"Save changes\"")),
        "{mcp_find}"
    );
    let role_find = client.tool_result(
        "browser_find",
        json!({ "role": "listitem", "max": 1, "context": 0 }),
    );
    assert_eq!(role_find["isError"], false, "{role_find}");
    assert_eq!(
        role_find["structuredContent"]["matches"]
            .as_array()
            .expect("matches")
            .len(),
        1
    );
    assert_eq!(role_find["structuredContent"]["truncated"], true);
    let bad_find = client.tool_result("browser_find", json!({ "role": "bogus" }));
    assert_eq!(bad_find["isError"], true);
    assert_eq!(bad_find["structuredContent"]["code"], "malformed_request");
    let unknown_find_arg = client.request(
        "tools/call",
        json!({ "name": "browser_find", "arguments": { "bogus": true } }),
    );
    assert_eq!(unknown_find_arg["error"]["code"], -32602);

    open_json(&socket, &server.url("/wait.html"));
    let condition = "document.getElementById('temp') === null";
    let cli_wait = cli_json(&[
        "wait",
        "--state",
        condition,
        "--timeout-ms",
        "3000",
        "--json",
        "--socket",
        &socket,
    ]);
    let mcp_wait = client.tool_result(
        "browser_wait",
        json!({ "state": condition, "timeoutMs": 3000 }),
    );
    assert_eq!(mcp_wait["isError"], false, "{mcp_wait}");
    assert_eq!(mcp_wait["structuredContent"], cli_wait);
    assert_eq!(mcp_wait["structuredContent"]["settled"], true);

    let screenshot_page = open_json(&socket, &server.url("/screenshot.html"));
    let screenshot_text = screenshot_page["snapshot"].as_str().expect("snapshot");
    let button_ref = find_ref(screenshot_text, "button", "Action");
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("annotated.png");
    let out_arg = out.to_string_lossy().into_owned();
    let mut cli_screenshot = cli_json(&[
        "screenshot",
        "--annotate",
        "--out",
        &out_arg,
        "--json",
        "--socket",
        &socket,
    ]);
    cli_screenshot
        .as_object_mut()
        .expect("screenshot object")
        .remove("path");

    let mcp_screenshot = client.tool_result("browser_screenshot", json!({ "annotate": true }));
    assert_eq!(mcp_screenshot["isError"], false, "{mcp_screenshot}");
    let structured = &mcp_screenshot["structuredContent"];
    assert_eq!(structured, &cli_screenshot);
    assert_eq!(structured["width"], 1280);
    assert_eq!(structured["height"], 800);
    assert_eq!(structured["format"], "png");
    let annotations = structured["annotations"].as_array().expect("annotations");
    assert_eq!(annotations.len(), 3);
    assert_eq!(annotations[1]["ref"], button_ref);
    let content = mcp_screenshot["content"].as_array().expect("content");
    assert_eq!(content.len(), 2);
    assert_eq!(content[0]["type"], "image");
    assert_eq!(content[0]["mimeType"], "image/png");
    assert_eq!(content[0]["data"], structured["imageBase64"]);
    let png = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        content[0]["data"].as_str().expect("image data").as_bytes(),
    )
    .expect("base64 png");
    assert_eq!(&png[..8], PNG_SIGNATURE);
    assert_eq!(content[1]["type"], "text");
    assert!(
        content[1]["text"]
            .as_str()
            .is_some_and(|text| text.contains("1280x800") && text.contains("3 annotation")),
        "{content:?}"
    );

    let plain_out = dir.path().join("plain.png");
    let plain_arg = plain_out.to_string_lossy().into_owned();
    let mut cli_plain = cli_json(&[
        "screenshot",
        "--out",
        &plain_arg,
        "--json",
        "--socket",
        &socket,
    ]);
    cli_plain
        .as_object_mut()
        .expect("screenshot object")
        .remove("path");
    let mcp_plain = client.tool_result("browser_screenshot", json!({}));
    assert_eq!(mcp_plain["isError"], false, "{mcp_plain}");
    assert_eq!(mcp_plain["structuredContent"], cli_plain);
    assert!(
        mcp_plain["structuredContent"]["annotations"]
            .as_array()
            .is_some_and(Vec::is_empty)
    );
    assert!(mcp_plain["structuredContent"].get("highlightBox").is_none());
    assert_eq!(mcp_plain["content"][0]["type"], "image");

    let status = client.wait_exit();
    assert!(status.success());
}

#[test]
fn challenge_navigation_surfaces_needs_human_metadata_in_structured_content() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let mut client = StdioClient::spawn(&socket, &[], &[]);
    client.initialize();

    let result = client.tool_result(
        "browser_act",
        json!({
            "ops": [{ "op": "navigate", "args": { "url": server.url("/challenge/cloudflare") } }]
        }),
    );
    assert_eq!(result["isError"], true, "{result}");
    let structured = &result["structuredContent"];
    assert_eq!(structured["code"], "needs_human");
    assert_eq!(structured["reason"], "challenge");
    assert_eq!(structured["vendor"], "cloudflare");
    assert_eq!(structured["retryable"], false);
    assert_eq!(structured["state"]["title"], "Just a moment...");
    let session = structured["session"].as_str().expect("session");
    assert!(
        result["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.starts_with("needs_human: ")),
        "{result}"
    );

    let mcp_snapshot = client.tool_result("browser_snapshot", json!({}));
    assert_eq!(mcp_snapshot["isError"], false, "{mcp_snapshot}");
    assert_eq!(
        mcp_snapshot["structuredContent"]["title"],
        "Just a moment..."
    );
    let snapshot = cli_json(&[
        "snapshot",
        "--json",
        "--session",
        session,
        "--socket",
        &socket,
    ]);
    assert_eq!(snapshot["title"], "Just a moment...");
    assert!(
        snapshot["snapshot"]
            .as_str()
            .is_some_and(|text| text.contains("Checking your browser")),
        "{snapshot}"
    );
    let status = client.wait_exit();
    assert!(status.success());
}
