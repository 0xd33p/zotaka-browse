use std::time::{Duration, Instant};

use serde_json::{Value, json};
use zotaka_protocol::{ActResult, Delta, ErrorCode, ProtocolError, Request, verbs};

use crate::support::{
    DaemonProcess, FixtureServer, error_of, find_ref, navigate, open, snapshot, start_daemon,
    start_daemon_with_args,
};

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
mod fidelity;
mod form;
mod refs;
mod settle;
