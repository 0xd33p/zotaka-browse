use zotaka_protocol::estimate_tokens_bytes;

use crate::support::DaemonGuard;
use crate::support::mcp::StdioClient;

const FIVE_TOOL_SCHEMA_BYTES: usize = 2533;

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
    let growth_bytes = bytes.saturating_sub(FIVE_TOOL_SCHEMA_BYTES);
    let growth_tokens = tokens.saturating_sub(estimate_tokens_bytes(FIVE_TOOL_SCHEMA_BYTES));
    eprintln!(
        "mcp tool schema bytes={bytes} estimated_tokens={tokens} baseline_bytes={FIVE_TOOL_SCHEMA_BYTES} growth_bytes={growth_bytes} growth_tokens={growth_tokens}"
    );
    assert!(bytes <= 4000, "tool schema grew to {bytes} bytes");
    assert!(tokens <= 1000, "tool schema grew to {tokens} tokens");
    assert!(
        growth_bytes <= 1200,
        "tool schema grew by {growth_bytes} bytes"
    );
    assert!(
        growth_tokens <= 300,
        "tool schema grew by {growth_tokens} tokens"
    );
    let status = client.wait_exit();
    assert!(status.success());
}
