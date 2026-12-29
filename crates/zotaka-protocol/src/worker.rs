use serde::{Deserialize, Serialize};

use crate::error::ErrorCode;
use crate::page::{ConsoleMessage, PageError};
use crate::request::SnapshotOptions;
use crate::session::{SessionOp, SessionReply};

pub const WORKER_PROTOCOL_VERSION: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkerRequest {
    Navigate {
        url: String,
        body: Vec<u8>,
        script_timeout_ms: u32,
        heap_max_bytes: u64,
        ref_floor: u64,
    },
    Act {
        op: String,
        reference: Option<String>,
        args: String,
    },
    Snapshot {
        options: SnapshotOptions,
    },
    OpenPage,
    Status,
    FetchResult {
        request_id: u64,
        url: String,
        status: u16,
        status_text: String,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
        error: Option<String>,
    },
    SessionResult {
        request_id: u64,
        reply: SessionReply,
    },
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkerResponse {
    Ready(WorkerReady),
    Navigated {
        url: String,
        title: String,
        generation: u64,
        page_errors: Vec<PageError>,
        console: Vec<ConsoleMessage>,
        reload: bool,
    },
    Snapshot {
        url: String,
        title: String,
        generation: u64,
        text: String,
        tree: String,
        next_ref: u64,
        page_errors: Vec<PageError>,
        console: Vec<ConsoleMessage>,
    },
    Acted {
        navigation: Option<String>,
        reload: bool,
        page_errors: Vec<PageError>,
    },
    PageOpened {
        tabs: u32,
        page_create_us: u32,
    },
    Fetch {
        request_id: u64,
        url: String,
        headers: Vec<(String, String)>,
    },
    Session {
        request_id: u64,
        op: SessionOp,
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
    pub js_snapshot_bytes: u64,
    pub js_snapshot_loaded: bool,
    pub page_create_us: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerStatus {
    pub tabs: u32,
    pub isolate_slots: u32,
    pub threads: u32,
    pub page_create_us: Option<u32>,
}
