use serde_json::Value;
use zotaka_protocol::ActResult;

use crate::support::{
    FixtureServer, act_result, cookies, find_ref, navigate, open, snapshot, start_daemon, storage,
};

#[test]
fn sr_login_posts_csrf_follows_redirect_and_keeps_session_on_reload() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/login.html"));
    assert_eq!(opened.title, "Login");

    let text = snapshot(&daemon, &opened.session).snapshot;
    let username = find_ref(&text, "textbox", "Username");
    let password = find_ref(&text, "textbox", "Password");
    let sign_in = find_ref(&text, "button", "Sign in");
    let wrong = act_result(
        &daemon,
        &opened.session,
        serde_json::json!([
            { "op": "type", "ref": username, "args": { "text": "ada" } },
            { "op": "type", "ref": password, "args": { "text": "wrong" } },
            { "op": "click", "ref": sign_in }
        ]),
    );
    assert_eq!(wrong.title, "Login");
    let wrong_snapshot = snapshot(&daemon, &opened.session).snapshot;
    assert!(
        wrong_snapshot.contains("- paragraph \"Invalid username or password\""),
        "{wrong_snapshot}"
    );
    assert!(
        cookies(&daemon, &opened.session)["cookies"]
            .as_array()
            .is_some_and(Vec::is_empty)
    );

    let text = snapshot(&daemon, &opened.session).snapshot;
    let username = find_ref(&text, "textbox", "Username");
    let password = find_ref(&text, "textbox", "Password");
    let sign_in = find_ref(&text, "button", "Sign in");
    let logged_in = act_result(
        &daemon,
        &opened.session,
        serde_json::json!([
            { "op": "type", "ref": username, "args": { "text": "ada" } },
            { "op": "type", "ref": password, "args": { "text": "secret" } },
            { "op": "click", "ref": sign_in }
        ]),
    );
    assert_eq!(logged_in.url, server.url("/account"));
    assert_eq!(logged_in.title, "Account");
    let authenticated = snapshot(&daemon, &opened.session);
    assert!(
        authenticated
            .snapshot
            .contains("- heading \"Welcome Ada\" [level=1]"),
        "{}",
        authenticated.snapshot
    );

    let jar: Value = cookies(&daemon, &opened.session);
    let session_cookie = jar["cookies"]
        .as_array()
        .expect("cookies")
        .iter()
        .find(|cookie| cookie["name"] == "session")
        .expect("session cookie");
    assert_eq!(session_cookie["value"], "ada-session");
    assert_eq!(session_cookie["path"], "/");
    assert_eq!(session_cookie["httpOnly"], true);
    assert_eq!(session_cookie["sameSite"], "lax");

    let saved = storage(&daemon, &opened.session);
    let origin = server.url("");
    assert_eq!(saved["localStorage"][origin.as_str()]["user"], "ada");
    assert_eq!(
        saved["sessionStorage"][origin.as_str()]["last_section"],
        "account"
    );

    let reloaded: ActResult = navigate(&daemon, Some(&opened.session), &server.url("/account"))
        .into_result()
        .expect("reload account");
    assert_eq!(reloaded.title, "Account");
    assert_eq!(reloaded.url, server.url("/account"));
    assert!(
        snapshot(&daemon, &opened.session)
            .snapshot
            .contains("Welcome Ada"),
        "session lost on reload"
    );
}
