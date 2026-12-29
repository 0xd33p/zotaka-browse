use serde_json::{Value, json};

use super::{assert_envelope, find_ref, open_json};
use crate::support::{DaemonGuard, FixtureServer, run_cli, stderr_of, stdout_of};

#[test]
fn observe_cli_emits_events_delta_and_error_envelopes() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();

    let opened = open_json(&socket, &server.url("/observe.html"));
    let session = opened["session"].as_str().expect("session").to_owned();
    let base = opened["revision"].as_u64().expect("revision");
    let go = find_ref(
        opened["snapshot"].as_str().expect("snapshot"),
        "button",
        "Go",
    );
    let batch = json!([{ "op": "click", "ref": go }]).to_string();
    let acted = run_cli(&["act", &batch, "--json", "--socket", &socket]);
    assert!(acted.status.success(), "stderr: {}", stderr_of(&acted));
    let act_value: Value = serde_json::from_str(&stdout_of(&acted)).expect("act json");
    let revision = act_value["revision"].as_u64().expect("revision");
    assert!(revision > base);

    let observed = run_cli(&[
        "observe",
        "--since",
        &base.to_string(),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(
        observed.status.success(),
        "stderr: {}",
        stderr_of(&observed)
    );
    let observe_value: Value = serde_json::from_str(&stdout_of(&observed)).expect("observe json");
    assert_eq!(observe_value["session"], session);
    assert_eq!(observe_value["revision"], revision);
    assert_eq!(observe_value["since"], base);
    let events = observe_value["events"].as_array().expect("events");
    for kind in ["action", "console", "network"] {
        assert!(
            events.iter().any(|event| event["type"] == kind),
            "missing {kind}: {events:?}"
        );
    }
    let delta = observe_value["delta"].as_object().expect("delta");
    assert!(
        delta["changed"]
            .as_array()
            .is_some_and(|changed| !changed.is_empty()),
        "{observe_value}"
    );

    let empty = run_cli(&[
        "observe",
        "--since",
        &revision.to_string(),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(empty.status.success(), "stderr: {}", stderr_of(&empty));
    let empty_value: Value = serde_json::from_str(&stdout_of(&empty)).expect("observe json");
    assert!(empty_value["events"].as_array().unwrap().is_empty());
    assert!(empty_value["delta"]["added"].as_array().unwrap().is_empty());
    assert!(
        empty_value["delta"]["changed"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let human_observe = run_cli(&["observe", "--since", &base.to_string(), "--socket", &socket]);
    assert!(
        human_observe.status.success(),
        "stderr: {}",
        stderr_of(&human_observe)
    );
    assert!(stdout_of(&human_observe).contains("events: "));

    let missing_since = run_cli(&["observe", "--json", "--socket", &socket]);
    assert!(!missing_since.status.success());
    let value: Value = serde_json::from_str(&stdout_of(&missing_since)).expect("error json");
    assert_envelope(&value, "malformed_request");
}
