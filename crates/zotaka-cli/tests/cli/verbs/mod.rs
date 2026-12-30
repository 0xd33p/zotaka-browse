use serde_json::Value;

use crate::support::{find_ref, run_cli, stderr_of, stdout_of};

fn assert_envelope(value: &Value, expected_code: &str) {
    assert_eq!(value["code"], expected_code, "{value}");
    assert!(
        value["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty()),
        "{value}"
    );
    assert!(value["retryable"].is_boolean(), "{value}");
    assert!(value.get("session").is_some(), "{value}");
    assert!(value.get("generation").is_some(), "{value}");
}

fn open_json(socket: &str, url: &str) -> Value {
    let opened = run_cli(&["open", url, "--json", "--socket", socket]);
    assert!(opened.status.success(), "stderr: {}", stderr_of(&opened));
    serde_json::from_str(&stdout_of(&opened)).expect("open json")
}

mod diagnostics;
mod observe;
mod read_find;
mod snapshot;
mod wait;
