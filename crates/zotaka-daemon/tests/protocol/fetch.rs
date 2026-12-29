use zotaka_protocol::PageErrorKind;

use crate::support::{FixtureServer, open, snapshot, start_daemon};

#[test]
fn fetch_success_non_2xx_headers_and_json_work() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/fetch-success.html"));
    assert_eq!(act.title, "Fetch Done");
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    let result = snapshot(&daemon, &act.session);
    for expected in [
        "- paragraph \"ok=true\"",
        "- paragraph \"status=200\"",
        "- paragraph \"statusText=OK\"",
        "- paragraph \"json=Fetch Data:2\"",
        "- paragraph \"text=true\"",
        "- paragraph \"header=yes\"",
        "- paragraph \"type=application/json; charset=utf-8\"",
        "- paragraph \"missing=false:404\"",
        "- paragraph \"echo=header-value\"",
    ] {
        assert!(
            result.snapshot.contains(expected),
            "missing {expected} in snapshot:\n{}",
            result.snapshot
        );
    }
    assert!(result.page_errors.is_empty(), "{:?}", result.page_errors);
}

#[test]
fn fetch_transport_failure_rejects_and_is_a_typed_network_page_error() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/fetch-failure.html"));
    assert_eq!(act.title, "Fetch Failure");
    assert_eq!(act.page_errors.len(), 1, "{:?}", act.page_errors);
    let error = &act.page_errors[0];
    assert_eq!(error.kind, PageErrorKind::Network);
    assert_eq!(error.source.as_deref(), Some(server.url("/drop").as_str()));
    assert!(!error.message.is_empty(), "{error:?}");
    let result = snapshot(&daemon, &act.session);
    assert!(
        result.snapshot.contains("- paragraph \"caught=true\""),
        "snapshot:\n{}",
        result.snapshot
    );
    assert_eq!(result.page_errors, act.page_errors);
}

#[test]
fn aborted_fetch_rejects_with_the_abort_reason() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/fetch-abort.html"));
    assert_eq!(act.title, "Abort Done");
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    let result = snapshot(&daemon, &act.session);
    for expected in [
        "- paragraph \"aborted=true\"",
        "- paragraph \"reason=custom-reason\"",
        "- paragraph \"event=listener,onabort\"",
        "- paragraph \"first=custom-reason\"",
        "- paragraph \"second=AbortError:This operation was aborted\"",
    ] {
        assert!(
            result.snapshot.contains(expected),
            "missing {expected} in snapshot:\n{}",
            result.snapshot
        );
    }
    assert!(result.page_errors.is_empty(), "{:?}", result.page_errors);
}

#[test]
fn xhr_get_json_headers_404_and_abort_work() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/xhr.html"));
    assert_eq!(act.title, "XHR Done");
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    let result = snapshot(&daemon, &act.session);
    for expected in [
        "- paragraph \"status=200\"",
        "- paragraph \"type=json\"",
        "- paragraph \"echo=xhr-value\"",
        "- paragraph \"header=yes\"",
        "- paragraph \"missing=404\"",
        "- paragraph \"abort=true:false:4\"",
        "- paragraph \"text=true\"",
        "- paragraph \"missingHeader=true\"",
        "- paragraph \"listener=true\"",
        "- paragraph \"states=1,4\"",
        "- paragraph \"error=true:0:4\"",
    ] {
        assert!(
            result.snapshot.contains(expected),
            "missing {expected} in snapshot:\n{}",
            result.snapshot
        );
    }
    assert!(result.page_errors.is_empty(), "{:?}", result.page_errors);
}

#[test]
fn unhandled_promise_rejections_become_typed_page_errors() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/unhandled-rejection.html"));
    assert_eq!(act.page_errors.len(), 2, "{:?}", act.page_errors);
    for error in &act.page_errors {
        assert_eq!(error.kind, PageErrorKind::Exception);
    }
    assert!(
        act.page_errors
            .iter()
            .any(|error| error.message.contains("rejected boom")),
        "{:?}",
        act.page_errors
    );
    assert!(
        act.page_errors
            .iter()
            .any(|error| error.message.contains("microtask boom")),
        "{:?}",
        act.page_errors
    );
    assert!(
        act.page_errors
            .iter()
            .all(|error| !error.message.contains("handled fine")),
        "{:?}",
        act.page_errors
    );
    let result = snapshot(&daemon, &act.session);
    assert_eq!(result.page_errors, act.page_errors);
}
