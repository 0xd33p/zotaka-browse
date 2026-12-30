use std::collections::HashSet;

use serde_json::{Value, json};
use zotaka_protocol::{ActResult, ProtocolError, Request, Response, SnapshotResult, verbs};

use super::DaemonProcess;

pub fn result_value(daemon: &DaemonProcess, request: Request) -> Value {
    daemon
        .request(&request)
        .into_result::<Value>()
        .expect("result value")
}

pub fn daemon_status(daemon: &DaemonProcess) -> Value {
    result_value(daemon, Request::bare(verbs::DAEMON_STATUS))
}

pub fn session_status(daemon: &DaemonProcess, session: &str) -> Value {
    result_value(
        daemon,
        Request::new(verbs::SESSION_STATUS, Some(session.to_owned()), Value::Null),
    )
}

pub fn cookies(daemon: &DaemonProcess, session: &str) -> Value {
    result_value(
        daemon,
        Request::new(verbs::COOKIES, Some(session.to_owned()), Value::Null),
    )
}

pub fn storage(daemon: &DaemonProcess, session: &str) -> Value {
    result_value(
        daemon,
        Request::new(verbs::STORAGE, Some(session.to_owned()), Value::Null),
    )
}

pub fn close_session(daemon: &DaemonProcess, session: &str) -> Response {
    daemon.request(&Request::new(
        verbs::SESSION_CLOSE,
        Some(session.to_owned()),
        Value::Null,
    ))
}

pub fn page_open(daemon: &DaemonProcess, session: &str) -> Response {
    daemon.request(&Request::new(
        verbs::PAGE_OPEN,
        Some(session.to_owned()),
        Value::Null,
    ))
}

pub fn open(daemon: &DaemonProcess, url: &str) -> ActResult {
    navigate(daemon, None, url)
        .into_result::<ActResult>()
        .expect("act result")
}

pub fn login_account(daemon: &DaemonProcess, session: &str) {
    let text = snapshot(daemon, session).snapshot;
    let username = find_ref(&text, "textbox", "Username");
    let password = find_ref(&text, "textbox", "Password");
    let sign_in = find_ref(&text, "button", "Sign in");
    let logged_in = act_result(
        daemon,
        session,
        serde_json::json!([
            { "op": "type", "ref": username, "args": { "text": "ada" } },
            { "op": "type", "ref": password, "args": { "text": "secret" } },
            { "op": "click", "ref": sign_in }
        ]),
    );
    assert_eq!(logged_in.title, "Account");
}

pub fn navigate(daemon: &DaemonProcess, session: Option<&str>, url: &str) -> Response {
    let params = serde_json::json!({
        "ops": [ { "op": "navigate", "args": { "url": url } } ]
    });
    daemon.request(&Request::new(
        verbs::ACT,
        session.map(str::to_owned),
        params,
    ))
}

pub fn snapshot_request(session: &str) -> Request {
    Request::new(verbs::SNAPSHOT, Some(session.to_owned()), Value::Null)
}

pub fn snapshot(daemon: &DaemonProcess, session: &str) -> SnapshotResult {
    daemon
        .request(&snapshot_request(session))
        .into_result::<SnapshotResult>()
        .expect("snapshot result")
}

pub fn snapshot_with(daemon: &DaemonProcess, session: &str, params: Value) -> SnapshotResult {
    daemon
        .request(&Request::new(
            verbs::SNAPSHOT,
            Some(session.to_owned()),
            params,
        ))
        .into_result::<SnapshotResult>()
        .expect("snapshot result")
}

pub fn snapshot_geometry(daemon: &DaemonProcess, session: &str) -> SnapshotResult {
    snapshot_with(daemon, session, json!({ "geometry": true }))
}

pub fn error_of(response: Response) -> ProtocolError {
    assert!(!response.ok, "expected an error response: {response:?}");
    response.error.expect("error envelope")
}

pub fn refs_in(snapshot: &str) -> HashSet<u64> {
    let mut refs = HashSet::new();
    let mut rest = snapshot;
    while let Some(start) = rest.find("[ref=e") {
        let after = &rest[start + 6..];
        let digits: String = after
            .chars()
            .take_while(|character| character.is_ascii_digit())
            .collect();
        refs.insert(digits.parse().expect("ref number"));
        rest = after;
    }
    refs
}

pub fn act_result(daemon: &DaemonProcess, session: &str, ops: Value) -> ActResult {
    daemon
        .request(&Request::new(
            verbs::ACT,
            Some(session.to_owned()),
            serde_json::json!({ "ops": ops }),
        ))
        .into_result::<ActResult>()
        .expect("act result")
}

pub fn find_ref(snapshot: &str, role: &str, name: &str) -> String {
    for line in snapshot.lines() {
        let role_match =
            line.contains(&format!("- {role} ")) || line.contains(&format!("- {role} ["));
        if !role_match || !line.contains(name) {
            continue;
        }
        if let Some(start) = line.find("[ref=") {
            let rest = &line[start + 5..];
            if let Some(end) = rest.find(']') {
                return rest[..end].to_owned();
            }
        }
    }
    panic!("missing ref for {role} {name} in:\n{snapshot}");
}
