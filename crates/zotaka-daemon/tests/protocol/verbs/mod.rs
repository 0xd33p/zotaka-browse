use serde_json::{Value, json};
use zotaka_protocol::{WaitResult, verbs};

use crate::support::{DaemonProcess, error_of};

fn send(
    daemon: &DaemonProcess,
    verb: &str,
    session: Option<&str>,
    params: Value,
) -> zotaka_protocol::Response {
    daemon.request(&zotaka_protocol::Request::new(
        verb,
        session.map(str::to_owned),
        params,
    ))
}

fn wait(daemon: &DaemonProcess, session: &str, params: Value) -> zotaka_protocol::Response {
    send(daemon, verbs::WAIT, Some(session), params)
}

fn observe(daemon: &DaemonProcess, session: &str, since: u64) -> zotaka_protocol::Response {
    send(
        daemon,
        verbs::OBSERVE,
        Some(session),
        json!({ "since": since }),
    )
}

fn read(daemon: &DaemonProcess, session: &str, params: Value) -> zotaka_protocol::Response {
    send(daemon, verbs::READ, Some(session), params)
}

fn find(daemon: &DaemonProcess, session: &str, params: Value) -> zotaka_protocol::Response {
    send(daemon, verbs::FIND, Some(session), params)
}

fn console(daemon: &DaemonProcess, session: &str) -> zotaka_protocol::Response {
    send(daemon, verbs::CONSOLE, Some(session), Value::Null)
}

fn network(daemon: &DaemonProcess, session: &str) -> zotaka_protocol::Response {
    send(daemon, verbs::NETWORK, Some(session), Value::Null)
}

fn download(daemon: &DaemonProcess, session: &str) -> zotaka_protocol::Response {
    send(daemon, verbs::DOWNLOAD, Some(session), Value::Null)
}

pub(super) fn wait_ok(
    daemon: &crate::support::DaemonProcess,
    session: &str,
    params: Value,
) -> WaitResult {
    wait(daemon, session, params)
        .into_result::<WaitResult>()
        .expect("wait result")
}

pub(super) fn wait_error(
    daemon: &crate::support::DaemonProcess,
    session: &str,
    params: Value,
) -> zotaka_protocol::ProtocolError {
    error_of(wait(daemon, session, params))
}

mod diagnostics;
mod find;
mod observe;
mod read;
mod wait;
mod wait_timeout;
