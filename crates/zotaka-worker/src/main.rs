mod actor;
mod engine;
mod probes;
mod sandbox;
mod watchdog;

use std::fs::File;
use std::io::BufReader;
use std::os::fd::FromRawFd;
use std::process::ExitCode;

use zotaka_js::FetchedResource;
use zotaka_protocol::worker_frame::{read_frame, write_frame};
use zotaka_protocol::{WorkerReady, WorkerRequest, WorkerResponse};

use crate::engine::WorkerEngine;

const IPC_FD: i32 = 3;

fn main() -> ExitCode {
    let file = unsafe { File::from_raw_fd(IPC_FD) };
    let handle = match file.try_clone() {
        Ok(duplicate) => duplicate,
        Err(_) => return ExitCode::FAILURE,
    };
    let mut reader = BufReader::new(handle);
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
    let mut fetch_sequence = 0u64;
    loop {
        let request: WorkerRequest = match read_frame(&mut reader) {
            Ok(request) => request,
            Err(zotaka_protocol::worker_frame::FrameError::Io) => return ExitCode::SUCCESS,
            Err(_) => return ExitCode::FAILURE,
        };
        let mut fetch =
            |url: &str, headers: &[(String, String)]| -> Result<FetchedResource, String> {
                fetch_sequence += 1;
                let request_id = fetch_sequence;
                write_frame(
                    &mut writer,
                    &WorkerResponse::Fetch {
                        request_id,
                        url: url.to_owned(),
                        headers: headers.to_vec(),
                    },
                )
                .map_err(|error| format!("failed to request subresource: {}", error.message()))?;
                let reply: WorkerRequest = read_frame(&mut reader).map_err(|error| {
                    format!("failed to read subresource reply: {}", error.message())
                })?;
                match reply {
                    WorkerRequest::FetchResult {
                        request_id: id,
                        url,
                        status,
                        status_text,
                        headers,
                        body,
                        error,
                    } if id == request_id => match error {
                        Some(message) => Err(message),
                        None => Ok(FetchedResource {
                            url,
                            status,
                            status_text,
                            headers,
                            body,
                        }),
                    },
                    _ => Err("unexpected message while waiting for subresource".to_owned()),
                }
            };
        let response = engine.handle(request, &mut fetch);
        let shutdown = matches!(response, WorkerResponse::Bye);
        if write_frame(&mut writer, &response).is_err() {
            return ExitCode::FAILURE;
        }
        if shutdown {
            return ExitCode::SUCCESS;
        }
    }
}

fn thread_count() -> u32 {
    std::fs::read_dir("/proc/self/task")
        .map(|entries| entries.count() as u32)
        .unwrap_or(1)
}
