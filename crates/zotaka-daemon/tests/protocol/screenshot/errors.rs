use serde_json::{Value, json};
use zotaka_protocol::{ErrorCode, Request, Response, ScreenshotResult, verbs};

use super::*;
use crate::support::{FixtureServer, error_of, open, start_daemon};

#[test]
fn screenshot_rejects_malformed_params_and_missing_sessions_with_typed_errors() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/fixture.html"));
    let missing_session = daemon.request(&Request::new(
        verbs::SCREENSHOT,
        None,
        json!({ "annotate": false }),
    ));
    let error = error_of(missing_session);
    assert_eq!(error.code, ErrorCode::MalformedRequest);

    let unknown_session = daemon.request(&Request::new(
        verbs::SCREENSHOT,
        Some("s999".to_owned()),
        json!({ "annotate": false }),
    ));
    let error = error_of(unknown_session);
    assert_eq!(error.code, ErrorCode::NotFound);
    assert_eq!(error.session.as_deref(), Some("s999"));

    let bad_type = daemon.request(&Request::new(
        verbs::SCREENSHOT,
        Some(opened.session.clone()),
        json!({ "annotate": "yes" }),
    ));
    let error = error_of(bad_type);
    assert_eq!(error.code, ErrorCode::MalformedRequest);

    let unknown_field = daemon.request(&Request::new(
        verbs::SCREENSHOT,
        Some(opened.session.clone()),
        json!({ "annotate": true, "extra": 1 }),
    ));
    let error = error_of(unknown_field);
    assert_eq!(error.code, ErrorCode::MalformedRequest);

    let null_params = daemon.request(&Request::new(
        verbs::SCREENSHOT,
        Some(opened.session.clone()),
        Value::Null,
    ));
    let result: ScreenshotResult = null_params
        .into_result::<ScreenshotResult>()
        .expect("null params");
    assert!(result.annotations.is_empty());
    assert_eq!((result.width, result.height), (1280, 800));
    let response: Response = daemon.request(&screenshot_request(&opened.session, false));
    assert!(response.ok);
}
