use std::time::Duration;

use serde_json::Value;
use zotaka_protocol::{ActResult, ErrorCode, Request, verbs};

use crate::support::{
    FixtureServer, cookies, error_of, kill_signal, navigate, open, process_alive, session_status,
    snapshot, snapshot_request, start_daemon, start_daemon_with_args, storage, wait_until,
};

mod cookies;
mod history;
mod history_navigation;
mod persistence;
mod storage;
mod transfer;

fn paragraph<'a>(snapshot_text: &'a str, prefix: &str) -> &'a str {
    snapshot_text
        .lines()
        .find(|line| line.contains(&format!("paragraph \"{prefix}")))
        .unwrap_or_else(|| panic!("missing paragraph {prefix} in:\n{snapshot_text}"))
}

fn cookie<'a>(cookies_value: &'a Value, name: &str) -> &'a Value {
    cookies_value["cookies"]
        .as_array()
        .expect("cookies array")
        .iter()
        .find(|cookie| cookie["name"] == name)
        .unwrap_or_else(|| panic!("missing cookie {name} in {cookies_value}"))
}

#[test]
fn state_fixture_persists_cookies_storage_and_history_across_reload() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/state.html"));
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    assert_eq!(act.title, "State Reloaded");
    let pushed = server.url("/state.html?step=2");
    assert_eq!(act.url, pushed);
    let result = snapshot(&daemon, &act.session);
    assert_eq!(result.url, pushed);
    assert_eq!(result.title, "State Reloaded");
    let cookie_line = paragraph(&result.snapshot, "cookie=");
    assert!(
        cookie_line.contains("client=one") && cookie_line.contains("server=cookievalue"),
        "{cookie_line}"
    );
    assert!(!cookie_line.contains("secret"), "{cookie_line}");
    assert!(
        result.snapshot.contains("- paragraph \"local=dark\""),
        "{}",
        result.snapshot
    );
    assert!(
        result.snapshot.contains("- paragraph \"session=1\""),
        "{}",
        result.snapshot
    );
    assert!(
        result
            .snapshot
            .contains(&format!("- paragraph \"href={pushed}\"")),
        "{}",
        result.snapshot
    );
    assert!(
        result.snapshot.contains("- paragraph \"state=2\""),
        "{}",
        result.snapshot
    );
    assert!(
        result.snapshot.contains("- paragraph \"length=2\""),
        "{}",
        result.snapshot
    );

    let jar = cookies(&daemon, &act.session);
    assert_eq!(jar["session"], act.session);
    assert_eq!(jar["cookies"].as_array().expect("cookies").len(), 3);
    let client = cookie(&jar, "client");
    assert_eq!(client["value"], "one");
    assert_eq!(client["domain"], "127.0.0.1");
    assert_eq!(client["path"], "/");
    assert_eq!(client["httpOnly"], false);
    assert_eq!(client["secure"], false);
    assert_eq!(client["sameSite"], "lax");
    assert_eq!(client["hostOnly"], true);
    assert!(client.get("expires").is_none(), "{client}");
    let server_cookie = cookie(&jar, "server");
    assert_eq!(server_cookie["value"], "cookievalue");
    let secret = cookie(&jar, "secret");
    assert_eq!(secret["value"], "hidden");
    assert_eq!(secret["httpOnly"], true);

    let stored = storage(&daemon, &act.session);
    let origin = server.url("");
    assert_eq!(stored["session"], act.session);
    assert_eq!(stored["localStorage"][origin.as_str()]["theme"], "dark");
    assert_eq!(stored["sessionStorage"][origin.as_str()]["reloaded"], "1");

    let fresh = open(&daemon, &server.url("/fixture.html"));
    assert_ne!(fresh.session, act.session);
    assert_eq!(fresh.title, "Zotaka Fixture");
    assert!(
        cookies(&daemon, &fresh.session)["cookies"]
            .as_array()
            .expect("cookies")
            .is_empty()
    );
    assert!(
        storage(&daemon, &fresh.session)["localStorage"]
            .as_object()
            .expect("local storage")
            .is_empty()
    );
    let fresh_echo: ActResult =
        navigate(&daemon, Some(&fresh.session), &server.url("/echo-cookie"))
            .into_result()
            .expect("fresh echo");
    assert_eq!(fresh_echo.title, "Cookie none");

    let first_echo: ActResult = navigate(&daemon, Some(&act.session), &server.url("/echo-cookie"))
        .into_result()
        .expect("first echo");
    assert!(
        first_echo.title.contains("client=one"),
        "{}",
        first_echo.title
    );
    assert!(
        first_echo.title.contains("server=cookievalue"),
        "{}",
        first_echo.title
    );
}

#[test]
fn incognito_default_writes_nothing_and_state_dir_saves_explicit_state() {
    let server = FixtureServer::start();
    let (dir, daemon) = start_daemon_with_args(&["--idle-timeout-ms", "150", "--warm-spares", "0"]);
    let status = crate::support::daemon_status(&daemon);
    assert!(status["quotas"]["state_dir"].is_null(), "{status}");
    let opened = open(&daemon, &server.url("/state.html"));
    assert!(wait_until(Duration::from_secs(4), || {
        let reply = daemon.request(&Request::new(
            verbs::SESSION_STATUS,
            Some(opened.session.clone()),
            Value::Null,
        ));
        matches!(
            reply.error.as_ref().map(|error| error.code),
            Some(ErrorCode::NotFound)
        )
    }));
    let mut entries = std::fs::read_dir(dir.path())
        .expect("read dir")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    entries.sort();
    assert_eq!(entries, vec!["zotakad.sock".to_owned()]);
    assert!(!dir.path().join("sessions").exists());

    let (_state_root, saved_daemon, state_dir) = crate::support::start_daemon_with_state(&[
        "--idle-timeout-ms",
        "150",
        "--warm-spares",
        "0",
    ]);
    let saved_open = open(&saved_daemon, &server.url("/state.html"));
    assert!(
        wait_until(Duration::from_secs(4), || {
            let reply = saved_daemon.request(&Request::new(
                verbs::SESSION_STATUS,
                Some(saved_open.session.clone()),
                Value::Null,
            ));
            matches!(
                reply.error.as_ref().map(|error| error.code),
                Some(ErrorCode::NotFound)
            )
        }),
        "explicit state dir session was not reaped"
    );
    let saved_path = state_dir.join(format!("{}.json", saved_open.session));
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(&saved_path).expect("saved state"))
            .expect("saved json");
    assert_eq!(saved["session"], saved_open.session);
    let origin = server.url("");
    assert_eq!(saved["local_storage"][origin.as_str()]["theme"], "dark");
    assert_eq!(saved["session_storage"][origin.as_str()]["reloaded"], "1");
    let jar = saved["cookie_jar"].as_array().expect("cookie jar");
    assert_eq!(jar.len(), 3, "{jar:?}");
    assert!(jar.iter().any(|cookie| cookie["name"] == "client"
        && cookie["value"] == "one"
        && cookie["sameSite"] == "lax"));
    assert!(
        saved["history"]["entries"]
            .as_array()
            .expect("entries")
            .len()
            == 2
    );
    assert_eq!(saved["history"]["index"], 1);
    assert!(
        saved["history"]["entries"][1]["url"]
            .as_str()
            .expect("history url")
            .ends_with("/state.html?step=2")
    );
    assert_eq!(saved["history"]["entries"][1]["state"], "{\"step\":2}");

    let fresh = open(&saved_daemon, &server.url("/echo-cookie"));
    assert_eq!(fresh.title, "Cookie none");
}

#[test]
fn session_state_survives_worker_crash_and_respawn() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/state.html"));
    let status = session_status(&daemon, &opened.session);
    let pid = status["worker_pid"].as_i64().expect("worker pid") as i32;
    kill_signal(pid, "9");
    assert!(wait_until(Duration::from_secs(2), || !process_alive(pid)));
    let failure = daemon.request(&snapshot_request(&opened.session));
    assert_eq!(error_of(failure).code, ErrorCode::WorkerCrashed);
    let retried = snapshot(&daemon, &opened.session);
    assert_eq!(retried.generation, 0);
    let jar = cookies(&daemon, &opened.session);
    assert_eq!(cookie(&jar, "client")["value"], "one");
    assert_eq!(cookie(&jar, "secret")["httpOnly"], true);
    let stored = storage(&daemon, &opened.session);
    let origin = server.url("");
    assert_eq!(stored["localStorage"][origin.as_str()]["theme"], "dark");
    assert_eq!(stored["sessionStorage"][origin.as_str()]["reloaded"], "1");
    let echo: ActResult = navigate(&daemon, Some(&opened.session), &server.url("/echo-cookie"))
        .into_result()
        .expect("echo after crash");
    assert!(echo.title.contains("client=one"), "{}", echo.title);
}
