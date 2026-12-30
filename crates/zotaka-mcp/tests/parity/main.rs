#[path = "../support/mod.rs"]
mod support;

mod act;
mod timeout;
mod verbs;
mod wait;

use serde_json::Value;

use support::{run_cli, stderr_of, stdout_of};

fn cli_act(socket: &str, session: &str, ops: &Value) -> Value {
    let batch = ops.to_string();
    let output = run_cli(&[
        "act",
        &batch,
        "--json",
        "--session",
        session,
        "--socket",
        socket,
    ]);
    assert!(
        output.status.success(),
        "stdout: {} stderr: {}",
        stdout_of(&output),
        stderr_of(&output)
    );
    serde_json::from_str(&stdout_of(&output)).expect("act json")
}

fn cli_act_error(socket: &str, session: &str, ops: &Value) -> Value {
    let batch = ops.to_string();
    let output = run_cli(&[
        "act",
        &batch,
        "--json",
        "--session",
        session,
        "--socket",
        socket,
    ]);
    assert!(!output.status.success(), "stdout: {}", stdout_of(&output));
    assert_eq!(output.status.code(), Some(1));
    serde_json::from_str(&stdout_of(&output)).expect("act error json")
}

fn normalize_sessions(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.remove("session");
            for child in map.values_mut() {
                normalize_sessions(child);
            }
        }
        Value::Array(items) => {
            for item in items {
                normalize_sessions(item);
            }
        }
        _ => {}
    }
}
