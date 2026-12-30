use serde_json::Value;

use super::{assert_envelope, open_json};
use crate::support::{DaemonGuard, FixtureServer, find_ref, run_cli, stderr_of, stdout_of};

#[test]
fn snapshot_cli_exposes_geometry_options_and_token_budget() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let opened = open_json(&socket, &server.url("/styled.html"));
    let default_text = opened["snapshot"].as_str().expect("default snapshot");
    assert!(!default_text.contains("[style="));
    assert!(!default_text.contains("[box="));

    let geometry = run_cli(&["snapshot", "--geometry", "--json", "--socket", &socket]);
    assert!(
        geometry.status.success(),
        "stderr: {}",
        stderr_of(&geometry)
    );
    let geometry_value: Value = serde_json::from_str(&stdout_of(&geometry)).expect("geometry json");
    assert_eq!(geometry_value["generation"], opened["generation"]);
    let geometry_text = geometry_value["snapshot"]
        .as_str()
        .expect("geometry snapshot");
    assert!(geometry_text.contains("[style="));
    assert!(geometry_text.contains("[box="));
    assert!(geometry_value["estimatedTokens"].as_u64().is_some());
    assert_eq!(geometry_value["truncated"], false);

    let heading_ref = find_ref(geometry_text, "heading", "Styled Fixture");
    let scoped = run_cli(&[
        "snapshot",
        "--interactive",
        "--visible",
        "--compact",
        "--depth",
        "1",
        "--scope",
        &heading_ref,
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(scoped.status.success(), "stderr: {}", stderr_of(&scoped));
    let scoped_value: Value = serde_json::from_str(&stdout_of(&scoped)).expect("scoped json");
    let scoped_text = scoped_value["snapshot"].as_str().expect("scoped snapshot");
    assert!(
        scoped_text.contains("- heading \"Styled Fixture\""),
        "{scoped_text}"
    );
    assert!(!scoped_text.contains("Hero copy"), "{scoped_text}");

    let budgeted = run_cli(&[
        "snapshot",
        "--max-tokens",
        "80",
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(
        budgeted.status.success(),
        "stderr: {}",
        stderr_of(&budgeted)
    );
    let budgeted_value: Value = serde_json::from_str(&stdout_of(&budgeted)).expect("budget json");
    assert_eq!(budgeted_value["truncated"], true);
    let estimate = budgeted_value["estimatedTokens"]
        .as_u64()
        .expect("estimate");
    assert!(estimate <= 80, "estimate {estimate} over budget");
    assert_eq!(
        estimate,
        zotaka_protocol::estimate_tokens(budgeted_value["snapshot"].as_str().expect("text"))
    );
    let human = run_cli(&["snapshot", "--max-tokens", "80", "--socket", &socket]);
    assert!(human.status.success(), "stderr: {}", stderr_of(&human));
    assert!(
        stdout_of(&human).contains("truncated"),
        "{}",
        stdout_of(&human)
    );

    let zero = run_cli(&[
        "snapshot",
        "--max-tokens",
        "0",
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(!zero.status.success());
    let zero_value: Value = serde_json::from_str(&stdout_of(&zero)).expect("error json");
    assert_envelope(&zero_value, "malformed_request");
    let bad_depth = run_cli(&["snapshot", "--depth", "nope", "--json", "--socket", &socket]);
    assert!(!bad_depth.status.success());
    let bad_depth_value: Value = serde_json::from_str(&stdout_of(&bad_depth)).expect("error json");
    assert_envelope(&bad_depth_value, "malformed_request");
}
