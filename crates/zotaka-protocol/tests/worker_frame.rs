use std::io::Cursor;

use zotaka_protocol::worker_frame::{FrameError, MAX_FRAME_BYTES, read_frame, write_frame};
use zotaka_protocol::{SnapshotOptions, WorkerRequest, WorkerResponse};

#[test]
fn worker_messages_round_trip_through_frames() {
    let requests = [
        WorkerRequest::Navigate {
            url: "http://example.test/".to_owned(),
            body: b"<html><title>x</title></html>".to_vec(),
            content_type: Some("text/html; charset=utf-8".to_owned()),
            script_timeout_ms: 1000,
            heap_max_bytes: 64 * 1024 * 1024,
            ref_floor: 0,
        },
        WorkerRequest::Act {
            op: "click".to_owned(),
            reference: Some("e1".to_owned()),
            args: "{}".to_owned(),
        },
        WorkerRequest::Snapshot {
            options: SnapshotOptions {
                geometry: true,
                max_tokens: Some(2000),
                ..SnapshotOptions::default()
            },
        },
        WorkerRequest::OpenPage,
        WorkerRequest::Status,
        WorkerRequest::FetchResult {
            request_id: 7,
            url: "http://example.test/app.js".to_owned(),
            status: 200,
            status_text: "OK".to_owned(),
            headers: vec![("content-type".to_owned(), "text/javascript".to_owned())],
            body: b"document.title = 'x'".to_vec(),
            error: None,
            pending: false,
        },
        WorkerRequest::WaitStep {
            check: zotaka_protocol::WaitCheck::Selector("#ready".to_owned()),
            deliveries: vec![zotaka_protocol::FetchDelivery {
                request_id: 9,
                url: "http://example.test/data.json".to_owned(),
                status: 200,
                status_text: "OK".to_owned(),
                headers: vec![("content-type".to_owned(), "application/json".to_owned())],
                body: b"{}".to_vec(),
                error: None,
            }],
        },
        WorkerRequest::Read {
            extract: zotaka_protocol::ReadExtract::Markdown,
        },
        WorkerRequest::Screenshot {
            annotate: true,
            highlight_ref: Some("e1".to_owned()),
        },
        WorkerRequest::SessionResult {
            request_id: 8,
            reply: zotaka_protocol::SessionReply::Text(Some("sid=1".to_owned())),
        },
        WorkerRequest::Shutdown,
    ];
    for request in requests {
        let mut wire = Vec::new();
        write_frame(&mut wire, &request).unwrap();
        let decoded: WorkerRequest = read_frame(&mut Cursor::new(wire)).unwrap();
        assert_eq!(decoded, request);
    }
    let responses = [
        WorkerResponse::Ready(zotaka_protocol::WorkerReady {
            protocol_version: 7,
            threads: 3,
            isolate_slots: 1,
            landlock_abi: Some(4),
            landlock_open_denied: true,
            seccomp_mode: 2,
            fork_denied: true,
            socket_denied: true,
            exec_denied: true,
            js_snapshot_bytes: 452016,
            js_snapshot_loaded: true,
            page_create_us: 2300,
        }),
        WorkerResponse::Navigated {
            url: "http://example.test/".to_owned(),
            title: "Post Script".to_owned(),
            generation: 1,
            page_errors: vec![
                zotaka_protocol::PageError::new(zotaka_protocol::PageErrorKind::Exception, "boom")
                    .at(
                        Some("http://example.test/#script-0".to_owned()),
                        Some(1),
                        Some(1),
                    ),
            ],
            console: vec![zotaka_protocol::ConsoleMessage {
                level: zotaka_protocol::ConsoleLevel::Log,
                message: "hello".to_owned(),
            }],
            reload: false,
        },
        WorkerResponse::Snapshot {
            url: "http://example.test/".to_owned(),
            title: "Post Script".to_owned(),
            generation: 1,
            text: "title: Post Script".to_owned(),
            tree: "- heading \"Post Script\" [level=1] [ref=e1]".to_owned(),
            next_ref: 1,
            truncated: false,
            estimated_tokens: 12,
            incomplete: Some(zotaka_protocol::Incomplete {
                reasons: vec!["canvas".to_owned()],
            }),
            page_errors: Vec::new(),
            console: Vec::new(),
        },
        WorkerResponse::Acted {
            navigation: Some(zotaka_protocol::NavigationTarget::post_multipart(
                "http://example.test/next",
                vec![zotaka_protocol::MultipartPart {
                    name: "document".to_owned(),
                    value: zotaka_protocol::MultipartValue::File { id: 2 },
                }],
            )),
            reload: false,
            page_errors: Vec::new(),
            target: Some(zotaka_protocol::ActionTarget {
                role: "button".to_owned(),
                name: "Go".to_owned(),
            }),
        },
        WorkerResponse::PageOpened {
            tabs: 2,
            page_create_us: 2100,
        },
        WorkerResponse::Fetch {
            request_id: 3,
            url: "http://example.test/app.js".to_owned(),
            headers: vec![("x-test".to_owned(), "alpha".to_owned())],
            kind: "fetch".to_owned(),
            defer: false,
            method: zotaka_protocol::NavigationMethod::Post,
            body: Some("field=value".to_owned()),
            content_type: Some("application/x-www-form-urlencoded".to_owned()),
            parts: vec![zotaka_protocol::MultipartPart {
                name: "document".to_owned(),
                value: zotaka_protocol::MultipartValue::File { id: 4 },
            }],
        },
        WorkerResponse::WaitStepped {
            met: true,
            check_error: None,
            url: "http://example.test/".to_owned(),
            title: "Post Script".to_owned(),
            generation: 1,
            page_errors: Vec::new(),
            console: Vec::new(),
        },
        WorkerResponse::Read {
            url: "http://example.test/".to_owned(),
            title: "Post Script".to_owned(),
            generation: 1,
            content: "# Post Script".to_owned(),
        },
        WorkerResponse::Screenshot {
            url: "http://example.test/".to_owned(),
            title: "Post Script".to_owned(),
            generation: 1,
            width: 1280,
            height: 800,
            png: vec![137, 80, 78, 71],
            annotations: vec![zotaka_protocol::ScreenshotAnnotation {
                number: 1,
                reference: "e1".to_owned(),
                role: "button".to_owned(),
                name: "Go".to_owned(),
                bounds: zotaka_protocol::ScreenshotBox {
                    x: 10.0,
                    y: 20.0,
                    width: 80.0,
                    height: 30.0,
                },
            }],
            highlight_box: Some(zotaka_protocol::ScreenshotBox {
                x: 10.0,
                y: 20.0,
                width: 80.0,
                height: 30.0,
            }),
            next_ref: 1,
        },
        WorkerResponse::Session {
            request_id: 4,
            op: zotaka_protocol::SessionOp::StorageSet {
                kind: zotaka_protocol::StorageKind::Local,
                url: "http://example.test/".to_owned(),
                key: "theme".to_owned(),
                value: "dark".to_owned(),
            },
        },
        WorkerResponse::Status(zotaka_protocol::WorkerStatus {
            tabs: 1,
            isolate_slots: 1,
            threads: 3,
            page_create_us: Some(2300),
        }),
        WorkerResponse::Error {
            code: zotaka_protocol::ErrorCode::ParseFailed,
            message: "bad".to_owned(),
        },
        WorkerResponse::Bye,
    ];
    for response in responses {
        let mut wire = Vec::new();
        write_frame(&mut wire, &response).unwrap();
        let decoded: WorkerResponse = read_frame(&mut Cursor::new(wire)).unwrap();
        assert_eq!(decoded, response);
    }
}

#[test]
fn malformed_frames_return_errors_without_panicking() {
    let mut empty = Cursor::new(0u32.to_be_bytes().to_vec());
    assert_eq!(
        read_frame::<_, WorkerRequest>(&mut empty),
        Err(FrameError::Empty)
    );
    let mut oversized = Cursor::new(((MAX_FRAME_BYTES + 1) as u32).to_be_bytes().to_vec());
    assert_eq!(
        read_frame::<_, WorkerRequest>(&mut oversized),
        Err(FrameError::TooLarge)
    );
    let mut truncated = Cursor::new(vec![0, 0, 0, 10, 1, 2]);
    assert_eq!(
        read_frame::<_, WorkerRequest>(&mut truncated),
        Err(FrameError::Io)
    );
    let mut corrupt = Cursor::new(vec![0, 0, 0, 2, 255, 255]);
    assert_eq!(
        read_frame::<_, WorkerRequest>(&mut corrupt),
        Err(FrameError::Decode)
    );
    let mut short_header = Cursor::new(vec![0u8, 0u8]);
    assert_eq!(
        read_frame::<_, WorkerResponse>(&mut short_header),
        Err(FrameError::Io)
    );
}
