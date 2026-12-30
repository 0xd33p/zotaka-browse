use serde_json::{Value, json};

use crate::support::mcp::StdioClient;
use crate::support::{DaemonGuard, cli_error_json, run_mcp_binary, stderr_of, stdout_of};
use crate::tool_names;

#[test]
fn stdio_tool_selector_exposes_subset_and_rejects_bad_flags() {
    let guard = DaemonGuard::empty();
    let socket = guard.socket_arg();

    let mut subset =
        StdioClient::spawn(&socket, &["--tools", "browser_read,browser_snapshot"], &[]);
    subset.initialize();
    let tools = subset.tools_list();
    assert_eq!(
        tool_names(&tools),
        vec!["browser_snapshot".to_owned(), "browser_read".to_owned()]
    );
    let hidden = subset.call_tool("browser_act", json!({ "ops": [] }));
    assert_eq!(hidden["error"]["code"], -32602);
    assert!(
        hidden["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("Unknown tool: browser_act")),
        "{hidden}"
    );
    let visible = subset.tool_result("browser_snapshot", json!({}));
    assert_eq!(visible["isError"], true);
    assert_eq!(visible["structuredContent"]["code"], "not_found");
    let status = subset.wait_exit();
    assert!(status.success());

    let mut from_env = StdioClient::spawn(
        &socket,
        &[],
        &[("ZOTAKA_MCP_TOOLS", "browser_wait,browser_read")],
    );
    from_env.initialize();
    assert_eq!(
        tool_names(&from_env.tools_list()),
        vec!["browser_wait".to_owned(), "browser_read".to_owned()]
    );
    let status = from_env.wait_exit();
    assert!(status.success());

    let mut flag_wins = StdioClient::spawn(
        &socket,
        &["--tools=browser_screenshot"],
        &[("ZOTAKA_MCP_TOOLS", "browser_read")],
    );
    flag_wins.initialize();
    assert_eq!(
        tool_names(&flag_wins.tools_list()),
        vec!["browser_screenshot".to_owned()]
    );
    let status = flag_wins.wait_exit();
    assert!(status.success());

    let mut empty_env = StdioClient::spawn(&socket, &[], &[("ZOTAKA_MCP_TOOLS", "  ")]);
    empty_env.initialize();
    assert_eq!(empty_env.tools_list().len(), 6);
    let status = empty_env.wait_exit();
    assert!(status.success());

    let bad_selector = run_mcp_binary(&["--tools", "browser_snapshot,browser_nope"], &[]);
    assert_eq!(bad_selector.status.code(), Some(2));
    let stderr = stderr_of(&bad_selector);
    assert!(
        stderr.contains("unknown tool in selector: browser_nope"),
        "{stderr}"
    );
    assert!(stderr.contains("browser_screenshot"), "{stderr}");
    assert!(stdout_of(&bad_selector).is_empty());

    let empty_selector = run_mcp_binary(&["--tools="], &[]);
    assert_eq!(empty_selector.status.code(), Some(2));
    assert!(
        stderr_of(&empty_selector).contains("tool selector entry is empty"),
        "{}",
        stderr_of(&empty_selector)
    );

    let help = run_mcp_binary(&["--help"], &[]);
    assert!(help.status.success(), "{}", stderr_of(&help));
    let help_text = stdout_of(&help);
    for expected in [
        "--tools",
        "ZOTAKA_MCP_TOOLS",
        "X-Zotaka-Session",
        "2026-07-28",
        "browser_snapshot",
        "browser_find",
        "--http",
    ] {
        assert!(
            help_text.contains(expected),
            "missing {expected}: {help_text}"
        );
    }

    let bad_http = run_mcp_binary(&["--http", "0.0.0.0:9000"], &[]);
    assert_eq!(bad_http.status.code(), Some(2));
    assert!(
        stderr_of(&bad_http).contains("loopback"),
        "{}",
        stderr_of(&bad_http)
    );

    let malformed_http = run_mcp_binary(&["--http", "not-an-address"], &[]);
    assert_eq!(malformed_http.status.code(), Some(2));

    let unknown_arg = run_mcp_binary(&["--bogus"], &[]);
    assert_eq!(unknown_arg.status.code(), Some(2));
    assert!(stderr_of(&unknown_arg).contains("unknown argument"));

    let positional = run_mcp_binary(&["extra"], &[]);
    assert_eq!(positional.status.code(), Some(2));
}

#[test]
fn stdio_never_auto_starts_daemon_and_reports_missing_session_like_cli() {
    let guard = DaemonGuard::empty();
    let socket = guard.socket_arg();
    let cli_error = cli_error_json(&["snapshot", "--json", "--socket", &socket]);
    assert!(!guard.socket_path().exists());

    let mut client = StdioClient::spawn(&socket, &[], &[]);
    client.initialize();
    let result = client.tool_result("browser_snapshot", json!({}));
    assert_eq!(result["isError"], true);
    assert_eq!(result["structuredContent"], cli_error);
    assert_eq!(result["structuredContent"]["code"], "not_found");
    assert_eq!(result["structuredContent"]["retryable"], false);
    assert_eq!(result["structuredContent"]["session"], Value::Null);
    assert_eq!(result["structuredContent"]["generation"], 0);
    assert!(
        result["structuredContent"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("no session found")),
        "{result}"
    );
    assert!(!guard.socket_path().exists());
    let status = client.wait_exit();
    assert!(status.success());
}
