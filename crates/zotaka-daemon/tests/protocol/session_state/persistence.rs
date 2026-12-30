use std::fs;
use std::os::unix::fs::PermissionsExt;

use serde_json::{Value, json};
use zotaka_protocol::{ActResult, Request, verbs};

use crate::support::{
    DaemonProcess, FixtureServer, act_result, close_session, cookies, daemon_status, find_ref,
    open, snapshot, start_daemon_with_state, storage,
};

fn login(daemon: &DaemonProcess, server: &FixtureServer, session: &str) {
    let text = snapshot(daemon, session).snapshot;
    let username = find_ref(&text, "textbox", "Username");
    let password = find_ref(&text, "textbox", "Password");
    let sign_in = find_ref(&text, "button", "Sign in");
    let logged_in = act_result(
        daemon,
        session,
        json!([
            { "op": "type", "ref": username, "args": { "text": "ada" } },
            { "op": "type", "ref": password, "args": { "text": "secret" } },
            { "op": "click", "ref": sign_in }
        ]),
    );
    assert_eq!(logged_in.url, server.url("/account"));
    assert_eq!(logged_in.title, "Account");
}

#[test]
fn state_dir_reloads_cookies_and_local_storage_after_daemon_restart() {
    let server = FixtureServer::start();
    let (root, mut first, state_dir) = start_daemon_with_state(&[]);
    let opened = open(&first, &server.url("/login.html"));
    assert_eq!(opened.title, "Login");
    login(&first, &server, &opened.session);
    let saved_before = storage(&first, &opened.session);
    let origin = server.url("");
    assert_eq!(saved_before["localStorage"][origin.as_str()]["user"], "ada");
    assert_eq!(
        saved_before["sessionStorage"][origin.as_str()]["last_section"],
        "account"
    );

    let stop = first.request(&Request::bare(verbs::DAEMON_STOP));
    assert!(stop.ok, "{stop:?}");
    assert!(first.wait_stop().success());
    let saved_path = state_dir.join(format!("{}.json", opened.session));
    assert!(saved_path.is_file(), "missing {}", saved_path.display());
    let mode = fs::metadata(&saved_path)
        .expect("saved metadata")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600, "saved state must be owner-only");
    let saved: Value = serde_json::from_str(&fs::read_to_string(&saved_path).expect("saved state"))
        .expect("saved json");
    assert_eq!(saved["session"], opened.session);

    let second_socket = root.path().join("second.sock");
    let second = DaemonProcess::start_with_state(&second_socket, &state_dir, &[]);
    let restored = open(&second, &server.url("/protected.html"));
    assert_eq!(restored.session, opened.session);
    assert_eq!(restored.title, "Protected");
    let restored_snapshot = snapshot(&second, &restored.session);
    assert_eq!(restored_snapshot.title, "Protected");
    assert!(
        restored_snapshot
            .snapshot
            .contains("- paragraph \"user=ada\""),
        "{}",
        restored_snapshot.snapshot
    );
    assert!(
        restored_snapshot
            .snapshot
            .contains("- paragraph \"old=null\""),
        "{}",
        restored_snapshot.snapshot
    );
    let jar = cookies(&second, &restored.session);
    assert!(
        jar["cookies"]
            .as_array()
            .expect("cookies")
            .iter()
            .any(|cookie| cookie["name"] == "session" && cookie["value"] == "ada-session"),
        "{jar}"
    );
    let restored_storage = storage(&second, &restored.session);
    assert_eq!(
        restored_storage["localStorage"][origin.as_str()]["user"],
        "ada"
    );
    assert!(
        restored_storage["sessionStorage"]
            .as_object()
            .expect("session storage")
            .is_empty(),
        "{restored_storage}"
    );

    let account: ActResult = {
        let response = second.request(&Request::new(
            verbs::ACT,
            Some(restored.session.clone()),
            json!({ "ops": [{ "op": "navigate", "args": { "url": server.url("/account") } }] }),
        ));
        response.into_result::<ActResult>().expect("account")
    };
    assert_eq!(account.title, "Account");
    let account_snapshot = snapshot(&second, &restored.session);
    assert!(
        account_snapshot.snapshot.contains("Welcome Ada"),
        "{}",
        account_snapshot.snapshot
    );
}

#[test]
fn session_close_saves_state_with_owner_only_permissions() {
    let server = FixtureServer::start();
    let (_root, daemon, state_dir) = start_daemon_with_state(&[]);
    let opened = open(&daemon, &server.url("/state.html"));
    assert_eq!(opened.title, "State Reloaded");
    let closed = close_session(&daemon, &opened.session);
    assert!(closed.ok, "{closed:?}");
    let saved_path = state_dir.join(format!("{}.json", opened.session));
    assert!(saved_path.is_file(), "missing {}", saved_path.display());
    let mode = fs::metadata(&saved_path)
        .expect("saved metadata")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600);
    let saved: Value = serde_json::from_str(&fs::read_to_string(&saved_path).expect("saved state"))
        .expect("saved json");
    let jar = saved["cookie_jar"].as_array().expect("cookie jar");
    assert!(jar.iter().any(|cookie| cookie["name"] == "client"
        && cookie["value"] == "one"
        && cookie["sameSite"] == "lax"));
    let origin = server.url("");
    assert_eq!(saved["local_storage"][origin.as_str()]["theme"], "dark");
}

#[test]
fn malformed_state_file_is_ignored_with_visible_warning_and_no_secret_in_logs() {
    let server = FixtureServer::start();
    let (_root, daemon, state_dir) = start_daemon_with_state(&[]);
    fs::create_dir_all(&state_dir).expect("state dir");
    fs::write(state_dir.join("s1.json"), "{not json TOPSECRET-COOKIE").expect("write malformed");
    let opened = open(&daemon, &server.url("/fixture.html"));
    assert_eq!(opened.title, "Zotaka Fixture");
    assert!(
        cookies(&daemon, &opened.session)["cookies"]
            .as_array()
            .expect("cookies")
            .is_empty()
    );
    let status = daemon_status(&daemon);
    let warnings = status["warnings"].as_array().expect("warnings");
    assert!(
        warnings.iter().any(|warning| warning
            .as_str()
            .is_some_and(|text| text.contains("s1.json"))),
        "{status}"
    );
    for warning in warnings {
        let text = warning.as_str().unwrap_or_default();
        assert!(
            !text.contains("TOPSECRET-COOKIE"),
            "warning leaked file content: {text}"
        );
    }
    let healthy = open(&daemon, &server.url("/fixture.html"));
    assert_eq!(healthy.title, "Zotaka Fixture");
}

#[test]
fn state_dir_ignores_malformed_shape_per_session_without_crashing() {
    let server = FixtureServer::start();
    let (_root, daemon, state_dir) = start_daemon_with_state(&[]);
    fs::create_dir_all(&state_dir).expect("state dir");
    fs::write(
        state_dir.join("s1.json"),
        r#"{"cookie_jar":"TOPSECRET-SHAPE"}"#,
    )
    .expect("write malformed shape");
    let opened = open(&daemon, &server.url("/fixture.html"));
    assert_eq!(opened.title, "Zotaka Fixture");
    let status = daemon_status(&daemon);
    let warnings = status["warnings"].as_array().expect("warnings");
    assert!(!warnings.is_empty(), "{status}");
    for warning in warnings {
        let text = warning.as_str().unwrap_or_default();
        assert!(!text.contains("TOPSECRET-SHAPE"), "{text}");
    }
}
