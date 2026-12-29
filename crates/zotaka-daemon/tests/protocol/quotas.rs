use zotaka_protocol::{ErrorCode, Request, verbs};

use crate::support::{
    FixtureServer, close_session, daemon_status, error_of, open, session_status,
    start_daemon_with_args,
};

#[test]
fn disk_quota_returns_quota_exceeded_with_retry_after() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon_with_args(&["--disk-max-bytes", "64"]);
    assert_eq!(daemon_status(&daemon)["quotas"]["disk_max_bytes"], 64);
    let failure = daemon.request(&Request::new(
        verbs::ACT,
        None,
        serde_json::json!({ "ops": [ { "op": "navigate", "args": { "url": server.url("/fixture.html") } } ] }),
    ));
    let error = error_of(failure);
    assert_eq!(error.code, ErrorCode::QuotaExceeded);
    assert!(error.retryable);
    assert_eq!(error.retry_after, Some(1));
    assert!(error.session.is_some());
    assert!(error.message.contains("disk quota"));
    assert!(daemon_status(&daemon)["posture"].is_object());
    assert_eq!(
        daemon_status(&daemon)["sessions"].as_array().unwrap().len(),
        0
    );

    let (_dir2, roomy) = start_daemon_with_args(&["--disk-max-bytes", "100000"]);
    let opened = open(&roomy, &server.url("/fixture.html"));
    let status = session_status(&roomy, &opened.session);
    let disk_bytes = status["disk_bytes"].as_u64().expect("disk bytes");
    assert!(disk_bytes > 0 && disk_bytes < 100000);
    assert_eq!(status["disk_max_bytes"], 100000);
    assert!(close_session(&roomy, &opened.session).ok);
}
