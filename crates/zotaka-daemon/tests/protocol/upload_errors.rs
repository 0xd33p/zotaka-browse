use std::fs;

use serde_json::{Value, json};
use zotaka_protocol::{ErrorCode, Request, verbs};

use crate::support::{
    FixtureServer, error_of, find_ref, open, session_status, snapshot, start_daemon,
    start_daemon_with_args,
};

fn upload(
    daemon: &crate::support::DaemonProcess,
    session: &str,
    reference: &str,
    paths: Value,
) -> zotaka_protocol::Response {
    daemon.request(&Request::new(
        verbs::ACT,
        Some(session.to_owned()),
        json!({ "ops": [ { "op": "upload", "ref": reference, "args": { "paths": paths } } ] }),
    ))
}

#[test]
fn upload_action_rejects_missing_directories_relative_oversized_and_quota() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let files = tempfile::tempdir().expect("tempdir");
    let valid = files.path().join("valid.txt");
    fs::write(&valid, b"hello upload").expect("write file");
    let opened = open(&daemon, &server.url("/upload.html"));
    let before = session_status(&daemon, &opened.session);
    let text = snapshot(&daemon, &opened.session).snapshot;
    let reference = find_ref(&text, "textbox", "Document");
    let missing = files.path().join("missing.txt");
    let error = error_of(upload(
        &daemon,
        &opened.session,
        &reference,
        json!([missing.to_string_lossy().into_owned()]),
    ));
    assert_eq!(error.code, ErrorCode::NotFound, "{error:?}");
    let error = error_of(upload(
        &daemon,
        &opened.session,
        &reference,
        json!([files.path().to_string_lossy().into_owned()]),
    ));
    assert_eq!(error.code, ErrorCode::Unsupported, "{error:?}");
    let error = error_of(upload(
        &daemon,
        &opened.session,
        &reference,
        json!(["relative.txt"]),
    ));
    assert_eq!(error.code, ErrorCode::MalformedRequest, "{error:?}");
    let error = error_of(upload(&daemon, &opened.session, &reference, json!([])));
    assert_eq!(error.code, ErrorCode::MalformedRequest, "{error:?}");
    let after = session_status(&daemon, &opened.session);
    assert_eq!(after["disk_bytes"], before["disk_bytes"]);

    let (_cap_dir, capped) = start_daemon_with_args(&["--upload-max-file-bytes", "4"]);
    let opened = open(&capped, &server.url("/upload.html"));
    let text = snapshot(&capped, &opened.session).snapshot;
    let reference = find_ref(&text, "textbox", "Document");
    let error = error_of(upload(
        &capped,
        &opened.session,
        &reference,
        json!([valid.to_string_lossy().into_owned()]),
    ));
    assert_eq!(error.code, ErrorCode::QuotaExceeded, "{error:?}");
    assert!(!error.retryable, "{error:?}");
    assert!(error.message.contains("upload file exceeds"), "{error:?}");

    let (_quota_dir, quota) = start_daemon_with_args(&["--disk-max-bytes", "4096"]);
    let opened = open(&quota, &server.url("/upload.html"));
    let large = files.path().join("large.bin");
    fs::write(&large, vec![b'x'; 4000]).expect("write large");
    let text = snapshot(&quota, &opened.session).snapshot;
    let reference = find_ref(&text, "textbox", "Document");
    let error = error_of(upload(
        &quota,
        &opened.session,
        &reference,
        json!([large.to_string_lossy().into_owned()]),
    ));
    assert_eq!(error.code, ErrorCode::QuotaExceeded, "{error:?}");
    assert!(error.message.contains("disk quota"), "{error:?}");

    let text = snapshot(&daemon, &opened.session).snapshot;
    let title = find_ref(&text, "textbox", "Title");
    let error = error_of(upload(
        &daemon,
        &opened.session,
        &title,
        json!([valid.to_string_lossy().into_owned()]),
    ));
    assert_eq!(error.code, ErrorCode::Unsupported, "{error:?}");
}
