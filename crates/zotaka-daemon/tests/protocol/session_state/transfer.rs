use std::collections::BTreeMap;

use serde_json::{Value, json};
use zotaka_protocol::{ActResult, ErrorCode, Request, verbs};

use crate::support::{
    FixtureServer, act_result, cookies, error_of, find_ref, navigate, open, snapshot, start_daemon,
    storage,
};

fn login(daemon: &crate::support::DaemonProcess, session: &str) {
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
    assert_eq!(logged_in.title, "Account");
}

fn export(daemon: &crate::support::DaemonProcess, session: &str) -> Value {
    daemon
        .request(&Request::new(
            verbs::STATE_EXPORT,
            Some(session.to_owned()),
            Value::Null,
        ))
        .into_result::<Value>()
        .expect("state export")
}

fn import(daemon: &crate::support::DaemonProcess, session: &str, document: Value) -> Value {
    daemon
        .request(&Request::new(
            verbs::STATE_IMPORT,
            Some(session.to_owned()),
            document,
        ))
        .into_result::<Value>()
        .expect("state import")
}

#[test]
fn state_export_and_import_move_login_between_sessions() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let first = open(&daemon, &server.url("/login.html"));
    login(&daemon, &first.session);
    let origin = server.url("");
    let document = export(&daemon, &first.session);
    assert_eq!(document["session"], first.session);
    assert_eq!(document["local_storage"][origin.as_str()]["user"], "ada");
    assert!(
        document["cookie_jar"]
            .as_array()
            .expect("cookie jar")
            .iter()
            .any(|cookie| cookie["name"] == "session"
                && cookie["value"] == "ada-session"
                && cookie["httpOnly"] == true),
        "{document}"
    );

    let second = open(&daemon, &server.url("/fixture.html"));
    assert_ne!(second.session, first.session);
    let imported = import(&daemon, &second.session, document);
    assert_eq!(imported["session"], second.session);
    assert_eq!(imported["imported"], true);
    assert!(imported["cookies"].as_u64().unwrap_or(0) >= 1, "{imported}");
    assert!(
        imported["local_storage_origins"].as_u64().unwrap_or(0) >= 1,
        "{imported}"
    );

    let jar = cookies(&daemon, &second.session);
    assert!(
        jar["cookies"]
            .as_array()
            .expect("cookies")
            .iter()
            .any(|cookie| cookie["name"] == "session" && cookie["value"] == "ada-session"),
        "{jar}"
    );
    let stored = storage(&daemon, &second.session);
    assert_eq!(stored["localStorage"][origin.as_str()]["user"], "ada");
    assert!(
        stored["sessionStorage"]
            .as_object()
            .expect("session storage")
            .is_empty(),
        "{stored}"
    );

    let protected: ActResult = navigate(
        &daemon,
        Some(&second.session),
        &server.url("/protected.html"),
    )
    .into_result()
    .expect("protected after import");
    assert_eq!(protected.title, "Protected");
    let protected_snapshot = snapshot(&daemon, &second.session);
    assert!(
        protected_snapshot
            .snapshot
            .contains("- paragraph \"user=ada\""),
        "{}",
        protected_snapshot.snapshot
    );
    assert!(
        protected_snapshot
            .snapshot
            .contains("- paragraph \"old=null\""),
        "{}",
        protected_snapshot.snapshot
    );
    let after = storage(&daemon, &second.session);
    assert!(
        after["sessionStorage"]
            .as_object()
            .expect("session storage")
            .is_empty(),
        "{after}"
    );
}

#[test]
fn state_import_applies_existing_cookie_rules() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let target = open(&daemon, &server.url("/fixture.html"));
    let origin = server.url("");
    let mut local_storage = BTreeMap::new();
    let mut entries = BTreeMap::new();
    entries.insert("theme".to_owned(), "dark".to_owned());
    local_storage.insert(origin.clone(), entries);
    let document = json!({
        "session": "source",
        "cookie_jar": [
            {
                "name": "__Host-good",
                "value": "ok",
                "domain": "127.0.0.1",
                "path": "/",
                "httpOnly": false,
                "secure": true,
                "sameSite": "lax",
                "hostOnly": true
            },
            {
                "name": "__Host-bad",
                "value": "no",
                "domain": "127.0.0.1",
                "path": "/",
                "httpOnly": false,
                "secure": false,
                "sameSite": "lax",
                "hostOnly": true
            },
            {
                "name": "expired",
                "value": "old",
                "domain": "127.0.0.1",
                "path": "/",
                "expires": 1,
                "httpOnly": false,
                "secure": false,
                "sameSite": "lax",
                "hostOnly": true
            },
            {
                "name": "kept",
                "value": "value",
                "domain": "127.0.0.1",
                "path": "/",
                "httpOnly": true,
                "secure": false,
                "sameSite": "lax",
                "hostOnly": true
            }
        ],
        "local_storage": local_storage
    });
    import(&daemon, &target.session, document);
    let jar = cookies(&daemon, &target.session);
    let cookies_list = jar["cookies"].as_array().expect("cookies");
    let names = cookies_list
        .iter()
        .map(|cookie| cookie["name"].as_str().unwrap_or_default().to_owned())
        .collect::<Vec<_>>();
    assert!(names.contains(&"kept".to_owned()), "{names:?}");
    assert!(names.contains(&"__Host-good".to_owned()), "{names:?}");
    assert!(!names.contains(&"__Host-bad".to_owned()), "{names:?}");
    assert!(!names.contains(&"expired".to_owned()), "{names:?}");
    let stored = storage(&daemon, &target.session);
    assert_eq!(stored["localStorage"][origin.as_str()]["theme"], "dark");
}

#[test]
fn malformed_state_import_returns_typed_error_and_daemon_stays_up() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let target = open(&daemon, &server.url("/fixture.html"));
    let bad = daemon.request(&Request::new(
        verbs::STATE_IMPORT,
        Some(target.session.clone()),
        json!({ "cookie_jar": "TOPSECRET-IMPORT" }),
    ));
    let error = error_of(bad);
    assert_eq!(error.code, ErrorCode::MalformedRequest);
    assert!(!error.message.contains("TOPSECRET-IMPORT"));
    let healthy = open(&daemon, &server.url("/fixture.html"));
    assert_eq!(healthy.title, "Zotaka Fixture");
    assert!(
        cookies(&daemon, &target.session)["cookies"]
            .as_array()
            .expect("cookies")
            .is_empty()
    );
}
