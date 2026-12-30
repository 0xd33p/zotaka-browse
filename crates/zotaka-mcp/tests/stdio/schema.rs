use zotaka_protocol::estimate_tokens_bytes;

use crate::support::DaemonGuard;
use crate::support::mcp::StdioClient;

#[test]
fn tool_schemas_stay_within_byte_and_token_budget() {
    let guard = DaemonGuard::empty();
    let socket = guard.socket_arg();
    let mut client = StdioClient::spawn(&socket, &[], &[]);
    client.initialize();
    let tools = client.tools_list();
    assert_eq!(tools.len(), 6);
    let bytes = serde_json::to_vec(&tools).expect("encoded tools").len();
    let tokens = estimate_tokens_bytes(bytes);
    eprintln!("mcp tool schema bytes={bytes} estimated_tokens={tokens}");
    assert!(bytes <= 4000, "tool schema grew to {bytes} bytes");
    assert!(tokens <= 1000, "tool schema grew to {tokens} tokens");
    let status = client.wait_exit();
    assert!(status.success());
}
