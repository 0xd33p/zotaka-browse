use serde_json::{Value, json};
use zotaka_protocol::verbs;

use crate::support::DaemonProcess;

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

mod diagnostics;
mod find;
mod observe;
mod read;
mod wait;
