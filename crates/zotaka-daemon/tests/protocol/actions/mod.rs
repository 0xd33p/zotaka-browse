use std::time::{Duration, Instant};

use serde_json::{Value, json};
use zotaka_protocol::{ActResult, Delta, ErrorCode, ProtocolError, Request, verbs};

use crate::support::{
    DaemonProcess, FixtureServer, error_of, navigate, open, snapshot, start_daemon,
    start_daemon_with_args,
};

fn find_ref(snapshot: &str, role: &str, name: &str) -> String {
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

fn act_request(session: &str, ops: Value) -> Request {
    Request::new(verbs::ACT, Some(session.to_owned()), json!({ "ops": ops }))
}

fn act(daemon: &DaemonProcess, session: &str, ops: Value) -> zotaka_protocol::Response {
    daemon.request(&act_request(session, ops))
}

fn act_ok(daemon: &DaemonProcess, session: &str, ops: Value) -> ActResult {
    act(daemon, session, ops)
        .into_result::<ActResult>()
        .expect("act result")
}

fn state_of(error: &ProtocolError) -> &ActResult {
    error.state.as_ref().expect("error carries reached state")
}

fn snapshot_of(daemon: &DaemonProcess, session: &str) -> String {
    snapshot(daemon, session).snapshot
}

mod blocked;
mod delta;
mod errors;
mod events;
mod form;
mod refs;
mod settle;
