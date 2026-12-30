use std::fs;

use serde_json::{Value, json};
use zotaka_protocol::{ErrorCode, ObserveResult, Request, SessionEvent, verbs};

use crate::support::{
    FixtureServer, act_result, error_of, find_ref, open, session_status, snapshot, start_daemon,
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
fn upload_action_exposes_files_and_multipart_form_submits_metadata() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let files = tempfile::tempdir().expect("tempdir");
    let path = files.path().join("report.txt");
    fs::write(&path, b"hello upload").expect("write file");
    let opened = open(&daemon, &server.url("/upload.html"));
    let before = session_status(&daemon, &opened.session);
    let before_bytes = before["disk_bytes"].as_u64().expect("disk bytes");
    let text = snapshot(&daemon, &opened.session).snapshot;
    let reference = find_ref(&text, "textbox", "Document");
    let uploaded: zotaka_protocol::ActResult = upload(
        &daemon,
        &opened.session,
        &reference,
        json!([path.to_string_lossy().into_owned()]),
    )
    .into_result()
    .expect("upload result");
    assert!(
        uploaded.page_errors.is_empty(),
        "{:?}",
        uploaded.page_errors
    );
    let after_upload = snapshot(&daemon, &opened.session);
    assert!(
        after_upload
            .snapshot
            .contains("- paragraph \"selection=1:report.txt:text/plain:12\""),
        "{}",
        after_upload.snapshot
    );
    assert!(
        !after_upload.snapshot.contains("hello upload"),
        "file bytes leaked into snapshot:\n{}",
        after_upload.snapshot
    );
    let after = session_status(&daemon, &opened.session);
    assert_eq!(after["disk_bytes"].as_u64(), Some(before_bytes + 12));

    let observed: ObserveResult = daemon
        .request(&Request::new(
            verbs::OBSERVE,
            Some(opened.session.clone()),
            json!({ "since": opened.revision }),
        ))
        .into_result()
        .expect("observe");
    let upload_event = observed
        .events
        .iter()
        .find_map(|event| match event {
            SessionEvent::Action { op, files, .. } if op == "upload" => Some(files.clone()),
            _ => None,
        })
        .expect("upload action event");
    assert_eq!(upload_event.len(), 1, "{upload_event:?}");
    assert_eq!(upload_event[0].name, "report.txt");
    assert_eq!(upload_event[0].size, 12);
    assert_eq!(upload_event[0].content_type, "text/plain");
    let observed_json = serde_json::to_string(&observed).expect("observe json");
    assert!(
        !observed_json.contains("hello upload"),
        "file bytes leaked into observe events: {observed_json}"
    );

    let text = snapshot(&daemon, &opened.session).snapshot;
    let title = find_ref(&text, "textbox", "Title");
    let submit = find_ref(&text, "button", "Upload");
    let result = act_result(
        &daemon,
        &opened.session,
        json!([
            { "op": "type", "ref": title, "args": { "text": "Quarterly" } },
            { "op": "click", "ref": submit }
        ]),
    );
    assert_eq!(result.title, "Upload Result");
    assert_eq!(result.url, server.url("/upload"));
    assert!(result.page_errors.is_empty(), "{:?}", result.page_errors);
    let submitted = snapshot(&daemon, &opened.session);
    for expected in [
        "- paragraph \"field:title=Quarterly\"",
        "- paragraph \"field:token=upload-token\"",
        "- paragraph \"field:upload=go\"",
        "- paragraph \"file:document:filename=report.txt\"",
        "- paragraph \"file:document:contentType=text/plain\"",
        "- paragraph \"file:document:bytes=12\"",
        "- paragraph \"file:document:sha256=2d119f1cd272958a492a144af600b9dc36531f73027b34073967345b027021b1\"",
    ] {
        assert!(
            submitted.snapshot.contains(expected),
            "missing {expected} in snapshot:\n{}",
            submitted.snapshot
        );
    }
    assert!(
        !submitted.snapshot.contains("hello upload"),
        "file bytes leaked into result snapshot:\n{}",
        submitted.snapshot
    );
    let logs = [
        verbs::CONSOLE,
        verbs::NETWORK,
        verbs::DOWNLOAD,
        verbs::OBSERVE,
    ];
    for verb in logs {
        let params = if verb == verbs::OBSERVE {
            json!({ "since": 0 })
        } else {
            Value::Null
        };
        let payload: Value = daemon
            .request(&Request::new(verb, Some(opened.session.clone()), params))
            .into_result()
            .unwrap_or_else(|error| panic!("{verb}: {error:?}"));
        let encoded = serde_json::to_string(&payload).expect("payload json");
        assert!(
            !encoded.contains("hello upload"),
            "file bytes leaked into {verb}: {encoded}"
        );
    }
    let network: Value = daemon
        .request(&Request::new(
            verbs::NETWORK,
            Some(opened.session.clone()),
            Value::Null,
        ))
        .into_result()
        .expect("network");
    assert!(
        network["requests"]
            .as_array()
            .expect("requests")
            .iter()
            .any(|request| request["method"] == "POST"
                && request["kind"] == "document"
                && request["url"] == server.url("/upload")),
        "{network}"
    );
}

#[test]
fn fetch_formdata_includes_selected_file_and_string_entries() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let files = tempfile::tempdir().expect("tempdir");
    let path = files.path().join("upload.txt");
    fs::write(&path, b"fetch upload file").expect("write file");
    let opened = open(&daemon, &server.url("/fetch-upload.html"));
    let text = snapshot(&daemon, &opened.session).snapshot;
    let reference = find_ref(&text, "textbox", "Attachment");
    act_result(
        &daemon,
        &opened.session,
        json!([
            { "op": "upload", "ref": reference, "args": { "paths": [path.to_string_lossy().into_owned()] } }
        ]),
    );
    let text = snapshot(&daemon, &opened.session).snapshot;
    let send = find_ref(&text, "button", "Send");
    let result = act_result(
        &daemon,
        &opened.session,
        json!([{ "op": "click", "ref": send }]),
    );
    assert_eq!(result.title, "Fetch Upload Done");
    assert!(result.page_errors.is_empty(), "{:?}", result.page_errors);
    let submitted = snapshot(&daemon, &opened.session);
    for expected in [
        "- paragraph \"status=200\"",
        "- paragraph \"field.title=Report\"",
        "- paragraph \"field.extra=value\"",
        "- paragraph \"file.doc.filename=upload.txt\"",
        "- paragraph \"file.doc.contentType=text/plain\"",
        "- paragraph \"file.doc.bytes=17\"",
        "- paragraph \"file.doc.sha256=8b5fd0d94217bbab2d76269324d57c84b52d77430084ab700dc02917025f9a9b\"",
    ] {
        assert!(
            submitted.snapshot.contains(expected),
            "missing {expected} in snapshot:\n{}",
            submitted.snapshot
        );
    }
    assert!(
        !submitted.snapshot.contains("fetch upload file"),
        "file bytes leaked into snapshot:\n{}",
        submitted.snapshot
    );
}

#[test]
fn upload_rejects_multiple_files_for_single_input_without_charging_quota() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let files = tempfile::tempdir().expect("tempdir");
    let first = files.path().join("first.txt");
    let second = files.path().join("second.txt");
    fs::write(&first, b"one").expect("write first");
    fs::write(&second, b"two").expect("write second");
    let opened = open(&daemon, &server.url("/upload.html"));
    let before = session_status(&daemon, &opened.session);
    let text = snapshot(&daemon, &opened.session).snapshot;
    let reference = find_ref(&text, "textbox", "Document");
    let error = error_of(upload(
        &daemon,
        &opened.session,
        &reference,
        json!([
            first.to_string_lossy().into_owned(),
            second.to_string_lossy().into_owned()
        ]),
    ));
    assert_eq!(error.code, ErrorCode::MalformedRequest, "{error:?}");
    let after = session_status(&daemon, &opened.session);
    assert_eq!(after["disk_bytes"], before["disk_bytes"]);
}
