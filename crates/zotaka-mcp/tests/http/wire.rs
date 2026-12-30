use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::{Value, json};

use crate::support::mcp::HttpServer;
use crate::support::{DaemonGuard, FixtureServer, open_json};
use crate::{legacy_headers, legacy_initialize, notify_initialized};

#[test]
fn http_accept_content_type_and_wire_errors() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let s1 = open_json(&socket, &server.url("/fixture.html"))["session"]
        .as_str()
        .expect("s1")
        .to_owned();
    let mcp = HttpServer::spawn(&socket, &[]);
    let (mcp_session, _) = legacy_initialize(&mcp);
    notify_initialized(&mcp, &mcp_session);
    let call_body = json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": { "name": "browser_snapshot", "arguments": {} } });

    let mut headers = legacy_headers(&mcp_session, Some(&s1));
    headers.push(("Accept", "text/event-stream"));
    let sse = mcp.post_json(&headers, &call_body);
    assert_eq!(sse.status, 200, "body: {}", sse.body);
    assert_eq!(sse.header("content-type"), Some("text/event-stream"));
    assert_eq!(sse.header("x-accel-buffering"), Some("no"));
    assert!(
        sse.body.starts_with("event: message\ndata: "),
        "{}",
        sse.body
    );
    let data_line = sse
        .body
        .lines()
        .find_map(|line| line.strip_prefix("data: "))
        .expect("SSE data line");
    let payload: Value = serde_json::from_str(data_line).expect("SSE JSON");
    assert_eq!(
        payload["result"]["structuredContent"]["title"],
        "Zotaka Fixture"
    );

    let mut bad_accept = legacy_headers(&mcp_session, Some(&s1));
    bad_accept.push(("Accept", "image/png"));
    let not_acceptable = mcp.post_json(&bad_accept, &call_body);
    assert_eq!(not_acceptable.status, 406);

    let plain = mcp.post_raw(&[("Content-Type", "text/plain")], &call_body.to_string());
    assert_eq!(plain.status, 415);

    let missing_type = mcp.request(
        "POST",
        "/mcp",
        &[("Accept", "application/json")],
        Some("{}"),
    );
    assert_eq!(missing_type.status, 415);

    let malformed = mcp.post_raw(&[], "{not json");
    assert_eq!(malformed.status, 400);
    assert_eq!(malformed.json()["error"]["code"], -32700);

    let batch = mcp.post_raw(&[], "[1,2]");
    assert_eq!(batch.status, 400);
    assert_eq!(batch.json()["error"]["code"], -32600);

    let other_path = mcp.request(
        "POST",
        "/other",
        &[("Content-Type", "application/json")],
        Some("{}"),
    );
    assert_eq!(other_path.status, 404);

    let mut stream = TcpStream::connect(mcp.addr()).expect("connect");
    stream
        .write_all(
            b"POST /mcp HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nAccept: application/json\r\nContent-Length: 20000000\r\n\r\n",
        )
        .expect("write oversized head");
    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .expect("read oversized response");
    let text = String::from_utf8_lossy(&raw);
    assert!(text.starts_with("HTTP/1.1 413 "), "{text}");
}

#[test]
fn http_concurrent_requests_route_and_sigint_stops_cleanly() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let s1 = open_json(&socket, &server.url("/fixture.html"))["session"]
        .as_str()
        .expect("s1")
        .to_owned();
    let s2 = open_json(&socket, &server.url("/article.html"))["session"]
        .as_str()
        .expect("s2")
        .to_owned();
    let mut mcp = HttpServer::spawn(&socket, &[]);
    let (mcp_session, _) = legacy_initialize(&mcp);
    notify_initialized(&mcp, &mcp_session);

    let mcp_ref = &mcp;
    let session_ref = mcp_session.as_str();
    let s1_ref = s1.as_str();
    let s2_ref = s2.as_str();
    std::thread::scope(|scope| {
        for index in 0..8 {
            let target = if index % 2 == 0 { s1_ref } else { s2_ref };
            let expected = if index % 2 == 0 {
                "Zotaka Fixture"
            } else {
                "Article Fixture"
            };
            scope.spawn(move || {
                let body = json!({
                    "jsonrpc": "2.0",
                    "id": 100 + index,
                    "method": "tools/call",
                    "params": { "name": "browser_snapshot", "arguments": {} }
                });
                let response = mcp_ref.post_json(&legacy_headers(session_ref, Some(target)), &body);
                assert_eq!(response.status, 200, "body: {}", response.body);
                let parsed = response.json();
                assert_eq!(parsed["result"]["isError"], false, "{parsed}");
                assert_eq!(parsed["result"]["structuredContent"]["session"], target);
                assert_eq!(parsed["result"]["structuredContent"]["title"], expected);
            });
        }
    });

    mcp.signal(libc::SIGINT);
    let status = mcp
        .wait_for_exit(Duration::from_secs(3))
        .expect("zotaka-mcp should stop on SIGINT");
    assert!(status.success(), "{status}");
    assert_eq!(status.code(), Some(0));
    assert!(mcp.stdout_lines().is_empty(), "{:?}", mcp.stdout_lines());
    assert!(
        mcp.stderr_lines()
            .iter()
            .any(|line| line.contains("listening on http://")),
        "{:?}",
        mcp.stderr_lines()
    );
}

#[test]
fn http_sigterm_stops_cleanly() {
    let guard = DaemonGuard::empty();
    let socket = guard.socket_arg();
    let mut mcp = HttpServer::spawn(&socket, &[]);
    mcp.signal(libc::SIGTERM);
    let status = mcp
        .wait_for_exit(Duration::from_secs(3))
        .expect("zotaka-mcp should stop on SIGTERM");
    assert!(status.success(), "{status}");
    assert_eq!(status.code(), Some(0));
    assert!(mcp.stdout_lines().is_empty(), "{:?}", mcp.stdout_lines());
    assert!(
        mcp.stderr_lines()
            .iter()
            .any(|line| line.contains("listening on http://")),
        "{:?}",
        mcp.stderr_lines()
    );
}
