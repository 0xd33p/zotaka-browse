use serde::{Deserialize, Serialize};

use crate::error::ErrorCode;
use crate::request::SnapshotOptions;

pub const WORKER_PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkerRequest {
    Navigate { url: String, body: Vec<u8> },
    Snapshot { options: SnapshotOptions },
    OpenPage,
    Status,
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkerResponse {
    Ready(WorkerReady),
    Navigated {
        url: String,
        title: String,
        generation: u64,
    },
    Snapshot {
        url: String,
        title: String,
        generation: u64,
        text: String,
    },
    PageOpened {
        tabs: u32,
    },
    Status(WorkerStatus),
    Error {
        code: ErrorCode,
        message: String,
    },
    Bye,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerReady {
    pub protocol_version: u32,
    pub threads: u32,
    pub isolate_slots: u32,
    pub landlock_abi: Option<u32>,
    pub landlock_open_denied: bool,
    pub seccomp_mode: u32,
    pub fork_denied: bool,
    pub socket_denied: bool,
    pub exec_denied: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerStatus {
    pub tabs: u32,
    pub isolate_slots: u32,
    pub threads: u32,
}
