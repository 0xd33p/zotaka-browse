mod actor;
mod engine;
mod probes;
mod sandbox;
mod watchdog;

use std::cell::{Cell, RefCell};
use std::fs::File;
use std::io::BufReader;
use std::os::fd::FromRawFd;
use std::process::ExitCode;

use zotaka_js::{FetchOutcome, FetchedResource};
use zotaka_protocol::worker_frame::{read_frame, write_frame};
use zotaka_protocol::{SessionReply, WorkerReady, WorkerRequest, WorkerResponse};

use crate::engine::{BridgeReply, BridgeRequest, WorkerEngine};

const IPC_FD: i32 = 3;

fn main() -> ExitCode {
    let file = unsafe { File::from_raw_fd(IPC_FD) };
    let handle = match file.try_clone() {
        Ok(duplicate) => duplicate,
        Err(_) => return ExitCode::FAILURE,
    };
    let reader = BufReader::new(handle);
    let mut writer = file;
    zotaka_js::init_v8();
    let mut engine = match WorkerEngine::spawn() {
        Ok(engine) => engine,
        Err(_) => return ExitCode::FAILURE,
    };
    let threads = thread_count();
    engine.set_threads(threads);
    let sandbox_report = sandbox::apply();
    if sandbox::thread_confine_failed() {
        return ExitCode::FAILURE;
    }
    let probe_report = probes::run();
    let ready = WorkerReady {
        protocol_version: zotaka_protocol::worker::WORKER_PROTOCOL_VERSION,
        threads,
        isolate_slots: 1,
        landlock_abi: sandbox_report.landlock_abi,
        landlock_open_denied: probe_report.open_denied,
        seccomp_mode: sandbox_report.seccomp_mode,
        fork_denied: probe_report.fork_denied,
        socket_denied: probe_report.socket_denied,
        exec_denied: probe_report.exec_denied,
        js_snapshot_bytes: engine.snapshot_bytes(),
        js_snapshot_loaded: engine.snapshot_loaded(),
        page_create_us: engine.page_create_us(),
    };
    if write_frame(&mut writer, &WorkerResponse::Ready(ready)).is_err() {
        return ExitCode::FAILURE;
    }
    let io = RefCell::new((writer, reader));
    let sequence = Cell::new(0u64);
    let mut bridge = |call: BridgeRequest| -> BridgeReply {
        let mut io = io.borrow_mut();
        let (writer, reader) = &mut *io;
        match call {
            BridgeRequest::Fetch(request) => {
                let request_id = next_id(&sequence);
                if write_frame(
                    writer,
                    &WorkerResponse::Fetch {
                        request_id,
                        url: request.url,
                        headers: request.headers,
                        kind: request.kind,
                        defer: request.defer,
                        method: request.method,
                        body: request.body,
                        content_type: request.content_type,
                        parts: request.parts,
                    },
                )
                .is_err()
                {
                    return BridgeReply::Fetch(FetchOutcome::Failed(
                        "failed to request subresource".to_owned(),
                    ));
                }
                let reply: WorkerRequest = match read_frame(reader) {
                    Ok(reply) => reply,
                    Err(error) => {
                        return BridgeReply::Fetch(FetchOutcome::Failed(format!(
                            "failed to read subresource reply: {}",
                            error.message()
                        )));
                    }
                };
                let result = match reply {
                    WorkerRequest::FetchResult {
                        request_id: id,
                        url,
                        status,
                        status_text,
                        headers,
                        body,
                        error,
                        pending,
                    } if id == request_id => {
                        if pending {
                            FetchOutcome::Pending(request_id)
                        } else {
                            match error {
                                Some(message) => FetchOutcome::Failed(message),
                                None => FetchOutcome::Ready(FetchedResource {
                                    url,
                                    status,
                                    status_text,
                                    headers,
                                    body,
                                }),
                            }
                        }
                    }
                    _ => FetchOutcome::Failed(
                        "unexpected message while waiting for subresource".to_owned(),
                    ),
                };
                BridgeReply::Fetch(result)
            }
            BridgeRequest::Session(op) => {
                let request_id = next_id(&sequence);
                if write_frame(
                    writer,
                    &WorkerResponse::Session {
                        request_id,
                        op: op.clone(),
                    },
                )
                .is_err()
                {
                    return BridgeReply::Session(SessionReply::Error(
                        "failed to request session state".to_owned(),
                    ));
                }
                let reply: WorkerRequest = match read_frame(reader) {
                    Ok(reply) => reply,
                    Err(error) => {
                        return BridgeReply::Session(SessionReply::Error(format!(
                            "failed to read session reply: {}",
                            error.message()
                        )));
                    }
                };
                let result = match reply {
                    WorkerRequest::SessionResult {
                        request_id: id,
                        reply,
                    } if id == request_id => reply,
                    _ => SessionReply::Error(
                        "unexpected message while waiting for session state".to_owned(),
                    ),
                };
                BridgeReply::Session(result)
            }
        }
    };
    loop {
        let request: WorkerRequest = match read_frame(&mut io.borrow_mut().1) {
            Ok(request) => request,
            Err(zotaka_protocol::worker_frame::FrameError::Io) => return ExitCode::SUCCESS,
            Err(_) => return ExitCode::FAILURE,
        };
        let response = engine.handle(request, &mut bridge);
        let shutdown = matches!(response, WorkerResponse::Bye);
        if write_frame(&mut io.borrow_mut().0, &response).is_err() {
            return ExitCode::FAILURE;
        }
        if shutdown {
            return ExitCode::SUCCESS;
        }
    }
}

fn next_id(sequence: &Cell<u64>) -> u64 {
    let id = sequence.get() + 1;
    sequence.set(id);
    id
}

fn thread_count() -> u32 {
    std::fs::read_dir("/proc/self/task")
        .map(|entries| entries.count() as u32)
        .unwrap_or(1)
}
