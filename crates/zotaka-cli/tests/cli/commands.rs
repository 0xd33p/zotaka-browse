use std::os::unix::net::UnixStream;

use serde_json::Value;

use crate::support::{DaemonGuard, FixtureServer, run_cli, stderr_of, stdout_of};

#[test]
fn open_prints_snapshot_with_refs_generation_url_and_title() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let url = server.url("/fixture.html");
    let output = run_cli(&["open", &url, "--socket", &guard.socket_arg()]);
    assert!(
        output.status.success(),
        "stdout: {} stderr: {}",
        stdout_of(&output),
        stderr_of(&output)
    );
    let stdout = stdout_of(&output);
    assert!(stdout.contains(&format!("url: {url}")));
    assert!(stdout.contains("title: Zotaka Fixture"));
    assert!(stdout.contains("generation: 1"));
    assert!(stdout.contains("- heading \"Zotaka Fixture\" [level=1] [ref=e"));
    assert!(stdout.contains("- link \"Read the docs\" [ref=e"));
    assert!(stdout.contains("- button \"Subscribe\" [ref=e"));
}

#[test]
fn open_json_prints_structured_snapshot_and_snapshot_is_repeatable() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let url = server.url("/fixture.html");
    let socket = guard.socket_arg();
    let open = run_cli(&["open", &url, "--json", "--socket", &socket]);
    assert!(open.status.success(), "stderr: {}", stderr_of(&open));
    let opened: Value = serde_json::from_str(&stdout_of(&open)).expect("open json");
    assert_eq!(opened["url"], url);
    assert_eq!(opened["title"], "Zotaka Fixture");
    assert_eq!(opened["generation"], 1);
    let session = opened["session"].as_str().expect("session id");
    let snapshot_text = opened["snapshot"].as_str().expect("snapshot text");
    assert!(snapshot_text.contains("[ref=e"));
    assert!(snapshot_text.contains("generation: 1"));

    let first = run_cli(&["snapshot", "--json", "--socket", &socket]);
    assert!(first.status.success(), "stderr: {}", stderr_of(&first));
    let first_value: Value = serde_json::from_str(&stdout_of(&first)).expect("snapshot json");
    assert_eq!(first_value["session"], session);
    assert_eq!(first_value["snapshot"], snapshot_text);
    assert_eq!(first_value["url"], url);
    assert_eq!(first_value["title"], "Zotaka Fixture");
    assert_eq!(first_value["generation"], 1);

    let second = run_cli(&["snapshot", "--json", "--socket", &socket]);
    assert!(second.status.success(), "stderr: {}", stderr_of(&second));
    let second_value: Value = serde_json::from_str(&stdout_of(&second)).expect("snapshot json");
    assert_eq!(first_value, second_value);

    let explicit = run_cli(&[
        "snapshot",
        "--json",
        "--session",
        session,
        "--socket",
        &socket,
    ]);
    assert!(
        explicit.status.success(),
        "stderr: {}",
        stderr_of(&explicit)
    );
    let explicit_value: Value = serde_json::from_str(&stdout_of(&explicit)).expect("snapshot json");
    assert_eq!(first_value, explicit_value);
}

#[test]
fn cookies_and_storage_print_typed_json_and_human_output_for_the_session() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let open = run_cli(&[
        "open",
        &server.url("/state.html"),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(open.status.success(), "stderr: {}", stderr_of(&open));
    let opened: Value = serde_json::from_str(&stdout_of(&open)).expect("open json");
    let session = opened["session"].as_str().expect("session").to_owned();
    assert_eq!(opened["title"], "State Reloaded");

    let cookies = run_cli(&["cookies", "--json", "--socket", &socket]);
    assert!(cookies.status.success(), "stderr: {}", stderr_of(&cookies));
    let cookies_value: Value = serde_json::from_str(&stdout_of(&cookies)).expect("cookies json");
    assert_eq!(cookies_value["session"], session);
    let list = cookies_value["cookies"].as_array().expect("cookie array");
    assert_eq!(list.len(), 3, "{cookies_value}");
    let secret = list
        .iter()
        .find(|cookie| cookie["name"] == "secret")
        .expect("secret cookie");
    assert_eq!(secret["value"], "hidden");
    assert_eq!(secret["httpOnly"], true);
    assert_eq!(secret["sameSite"], "lax");
    let client = list
        .iter()
        .find(|cookie| cookie["name"] == "client")
        .expect("client cookie");
    assert_eq!(client["value"], "one");
    assert_eq!(client["domain"], "127.0.0.1");
    assert_eq!(client["path"], "/");
    assert_eq!(client["httpOnly"], false);
    assert_eq!(client["secure"], false);
    assert_eq!(client["hostOnly"], true);
    let explicit = run_cli(&[
        "cookies",
        "--json",
        "--session",
        &session,
        "--socket",
        &socket,
    ]);
    assert!(
        explicit.status.success(),
        "stderr: {}",
        stderr_of(&explicit)
    );
    let explicit_value: Value = serde_json::from_str(&stdout_of(&explicit)).expect("cookies json");
    assert_eq!(explicit_value, cookies_value);

    let storage = run_cli(&["storage", "--json", "--socket", &socket]);
    assert!(storage.status.success(), "stderr: {}", stderr_of(&storage));
    let storage_value: Value = serde_json::from_str(&stdout_of(&storage)).expect("storage json");
    let origin = server.url("");
    assert_eq!(storage_value["session"], session);
    assert_eq!(
        storage_value["localStorage"][origin.as_str()]["theme"],
        "dark"
    );
    assert_eq!(
        storage_value["sessionStorage"][origin.as_str()]["reloaded"],
        "1"
    );

    let human_cookies = run_cli(&["cookies", "--socket", &socket]);
    assert!(human_cookies.status.success());
    let cookie_text = stdout_of(&human_cookies);
    assert!(cookie_text.contains("client=one"), "{cookie_text}");
    assert!(cookie_text.contains("secret=hidden"), "{cookie_text}");
    let human_storage = run_cli(&["storage", "--socket", &socket]);
    assert!(human_storage.status.success());
    let storage_text = stdout_of(&human_storage);
    assert!(storage_text.contains("localStorage:"), "{storage_text}");
    assert!(storage_text.contains("theme=dark"), "{storage_text}");
    assert!(storage_text.contains("reloaded=1"), "{storage_text}");
}

#[test]
fn daemon_stop_stops_auto_started_daemon() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let url = server.url("/fixture.html");
    let socket = guard.socket_arg();
    let open = run_cli(&["open", &url, "--json", "--socket", &socket]);
    assert!(open.status.success(), "stderr: {}", stderr_of(&open));
    assert!(guard.socket_path().exists());
    let snapshot = run_cli(&["snapshot", "--json", "--socket", &socket]);
    assert!(
        snapshot.status.success(),
        "stderr: {}",
        stderr_of(&snapshot)
    );
    let stop = run_cli(&["daemon", "stop", "--socket", &socket]);
    assert!(stop.status.success(), "stderr: {}", stderr_of(&stop));
    assert!(!guard.socket_path().exists());
    assert!(UnixStream::connect(guard.socket_path()).is_err());
}
