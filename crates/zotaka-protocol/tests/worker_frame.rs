use std::io::Cursor;

use zotaka_protocol::worker_frame::{FrameError, MAX_FRAME_BYTES, read_frame, write_frame};
use zotaka_protocol::{SnapshotOptions, WorkerRequest, WorkerResponse};

#[test]
fn worker_messages_round_trip_through_frames() {
    let requests = [
        WorkerRequest::Navigate {
            url: "http://example.test/".to_owned(),
            body: b"<html><title>x</title></html>".to_vec(),
        },
        WorkerRequest::Snapshot {
            options: SnapshotOptions::default(),
        },
        WorkerRequest::OpenPage,
        WorkerRequest::Status,
        WorkerRequest::Shutdown,
    ];
    for request in requests {
        let mut wire = Vec::new();
        write_frame(&mut wire, &request).unwrap();
        let decoded: WorkerRequest = read_frame(&mut Cursor::new(wire)).unwrap();
        assert_eq!(decoded, request);
    }
    let response = WorkerResponse::Ready(zotaka_protocol::WorkerReady {
        protocol_version: 1,
        threads: 1,
        isolate_slots: 1,
        landlock_abi: Some(4),
        landlock_open_denied: true,
        seccomp_mode: 2,
        fork_denied: true,
        socket_denied: true,
        exec_denied: true,
    });
    let mut wire = Vec::new();
    write_frame(&mut wire, &response).unwrap();
    let decoded: WorkerResponse = read_frame(&mut Cursor::new(wire)).unwrap();
    assert_eq!(decoded, response);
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
