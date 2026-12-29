mod engine;
mod probes;
mod sandbox;

use std::fs::File;
use std::io::BufReader;
use std::os::fd::FromRawFd;
use std::process::ExitCode;

use zotaka_protocol::worker_frame::{read_frame, write_frame};
use zotaka_protocol::{WorkerReady, WorkerRequest, WorkerResponse};

use crate::engine::WorkerEngine;

const IPC_FD: i32 = 3;

fn main() -> ExitCode {
    let threads = thread_count();
    let file = unsafe { File::from_raw_fd(IPC_FD) };
    let handle = match file.try_clone() {
        Ok(duplicate) => duplicate,
        Err(_) => return ExitCode::FAILURE,
    };
    let mut reader = BufReader::new(handle);
    let mut writer = file;
    let sandbox_report = sandbox::apply();
    let probe_report = probes::run();
    let mut engine = WorkerEngine::new();
    let ready = WorkerReady {
        protocol_version: zotaka_protocol::worker::WORKER_PROTOCOL_VERSION,
        threads,
        isolate_slots: engine.isolate_slots(),
        landlock_abi: sandbox_report.landlock_abi,
        landlock_open_denied: probe_report.open_denied,
        seccomp_mode: sandbox_report.seccomp_mode,
        fork_denied: probe_report.fork_denied,
        socket_denied: probe_report.socket_denied,
        exec_denied: probe_report.exec_denied,
    };
    if write_frame(&mut writer, &WorkerResponse::Ready(ready)).is_err() {
        return ExitCode::FAILURE;
    }
    loop {
        let request: WorkerRequest = match read_frame(&mut reader) {
            Ok(request) => request,
            Err(zotaka_protocol::worker_frame::FrameError::Io) => return ExitCode::SUCCESS,
            Err(_) => return ExitCode::FAILURE,
        };
        let response = engine.handle(request);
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
