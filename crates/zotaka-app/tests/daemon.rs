#[allow(dead_code)]
#[path = "support/mod.rs"]
mod support;

use std::time::Duration;

use serde_json::json;
use zotaka_app::client::Client;
use zotaka_app::daemon::ensure_daemon_with;
use zotaka_app::watch::Watcher;
use zotaka_protocol::{ActResult, ErrorCode, Request, verbs};

#[test]
fn watcher_auto_starts_the_daemon_and_lists_sessions() {
    let dir = tempfile::tempdir().expect("tempdir");
    let socket = dir.path().join("zotaka").join("zotakad.sock");
    let missing = dir.path().join("missing-zotakad");
    let error = ensure_daemon_with(&socket, &missing).expect_err("missing daemon binary fails");
    assert_eq!(error.code, ErrorCode::DaemonUnavailable);
    assert!(error.retryable);
    assert!(!Client::new(socket.clone()).reachable());

    let previous = std::env::var_os("ZOTAKA_DAEMON_BIN");
    unsafe {
        std::env::set_var("ZOTAKA_DAEMON_BIN", support::daemon_binary());
    }
    let server = support::FixtureServer::start();
    let mut watcher = Watcher::spawn(socket.clone(), None);
    assert!(support::wait_until(Duration::from_secs(8), || {
        Client::new(socket.clone()).reachable() && watcher.shared().daemon_error().is_none()
    }));
    let client = Client::new(socket.clone());
    let opened: ActResult = client
        .result(Request::new(
            verbs::ACT,
            None,
            json!({ "ops": [{ "op": "navigate", "args": { "url": server.url("/app.html") } }] }),
        ))
        .expect("open session");
    assert!(support::wait_until(Duration::from_secs(5), || {
        watcher
            .shared()
            .sessions()
            .iter()
            .any(|summary| summary.id == opened.session)
    }));
    watcher.stop();
    let _ = client.send(&Request::bare(verbs::DAEMON_STOP));
    assert!(support::wait_until(Duration::from_secs(3), || {
        !client.reachable()
    }));
    match previous {
        Some(value) => unsafe {
            std::env::set_var("ZOTAKA_DAEMON_BIN", value);
        },
        None => unsafe {
            std::env::remove_var("ZOTAKA_DAEMON_BIN");
        },
    }
}
