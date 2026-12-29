use serde_json::{Value, json};

use super::{assert_envelope, find_ref, open_json};
use crate::support::{DaemonGuard, FixtureServer, run_cli, stderr_of, stdout_of};

#[test]
fn console_network_and_download_cli_emit_typed_output() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();

    let opened = open_json(&socket, &server.url("/diagnostics.html"));
    let session = opened["session"].as_str().expect("session").to_owned();

    let console_output = run_cli(&["console", "--json", "--socket", &socket]);
    assert!(
        console_output.status.success(),
        "stderr: {}",
        stderr_of(&console_output)
    );
    let console_value: Value =
        serde_json::from_str(&stdout_of(&console_output)).expect("console json");
    assert_eq!(console_value["session"], session);
    let messages = console_value["messages"].as_array().expect("messages");
    assert_eq!(messages.len(), 4);
    assert_eq!(messages[0]["level"], "log");
    assert_eq!(messages[0]["message"], "log-entry");
    assert!(messages[0]["id"].is_u64());
    assert!(messages[0]["atMs"].is_u64());

    let human_console = run_cli(&["console", "--socket", &socket]);
    assert!(human_console.status.success());
    let console_text = stdout_of(&human_console);
    assert!(console_text.contains("#1 log log-entry"), "{console_text}");

    let network_output = run_cli(&["network", "--json", "--socket", &socket]);
    assert!(
        network_output.status.success(),
        "stderr: {}",
        stderr_of(&network_output)
    );
    let network_value: Value =
        serde_json::from_str(&stdout_of(&network_output)).expect("network json");
    assert_eq!(network_value["session"], session);
    let requests = network_value["requests"].as_array().expect("requests");
    let slow = requests
        .iter()
        .find(|request| {
            request["url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/slow"))
        })
        .expect("slow request");
    assert_eq!(slow["kind"], "fetch");
    assert!(slow["durationMs"].as_u64().unwrap_or(0) >= 100);
    let human_network = run_cli(&["network", "--socket", &socket]);
    assert!(human_network.status.success());
    let network_text = stdout_of(&human_network);
    assert!(network_text.contains("GET"), "{network_text}");
    assert!(network_text.contains("/slow"), "{network_text}");

    let download_page = open_json(&socket, &server.url("/download.html"));
    let link = find_ref(
        download_page["snapshot"].as_str().expect("snapshot"),
        "link",
        "Download report",
    );
    let batch = json!([{ "op": "click", "ref": link }]).to_string();
    let acted = run_cli(&["act", &batch, "--json", "--socket", &socket]);
    assert!(acted.status.success(), "stderr: {}", stderr_of(&acted));
    let download_output = run_cli(&["download", "--json", "--socket", &socket]);
    assert!(
        download_output.status.success(),
        "stderr: {}",
        stderr_of(&download_output)
    );
    let download_value: Value =
        serde_json::from_str(&stdout_of(&download_output)).expect("download json");
    assert_eq!(download_value["session"], download_page["session"]);
    let downloads = download_value["downloads"].as_array().expect("downloads");
    assert_eq!(downloads.len(), 1, "{download_value}");
    assert_eq!(downloads[0]["filename"], "report.txt");
    assert_eq!(downloads[0]["url"], server.url("/download"));
    assert_eq!(downloads[0]["id"], 1);
    assert!(downloads[0]["bytes"].is_u64());
    assert!(downloads[0]["startedMs"].is_u64());
    assert!(downloads[0]["durationMs"].is_u64());
    let human_download = run_cli(&["download", "--socket", &socket]);
    assert!(human_download.status.success());
    assert!(stdout_of(&human_download).contains("report.txt"));

    let unknown = run_cli(&[
        "console",
        "--session",
        "s999",
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(!unknown.status.success());
    let value: Value = serde_json::from_str(&stdout_of(&unknown)).expect("error json");
    assert_envelope(&value, "not_found");
    assert_eq!(value["session"], "s999");
}
