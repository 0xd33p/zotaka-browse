use serde::{Deserialize, Serialize};

use crate::act::{ActionTarget, MultipartPart, NavigationMethod, NavigationTarget};
use crate::error::ErrorCode;
use crate::page::{ConsoleMessage, PageError};
use crate::read::ReadExtract;
use crate::request::SnapshotOptions;
use crate::screenshot::{ScreenshotAnnotation, ScreenshotBox};
use crate::session::{SessionOp, SessionReply};
use crate::snapshot::Incomplete;
use crate::wait::WaitCheck;

pub const WORKER_PROTOCOL_VERSION: u32 = 12;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkerRequest {
    Navigate {
        url: String,
        body: Vec<u8>,
        content_type: Option<String>,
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
        pending: bool,
    },
    WaitStep {
        check: WaitCheck,
        deliveries: Vec<FetchDelivery>,
    },
    Read {
        extract: ReadExtract,
    },
    Screenshot {
        annotate: bool,
        highlight_ref: Option<String>,
    },
    SessionResult {
        request_id: u64,
        reply: SessionReply,
    },
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
        truncated: bool,
        estimated_tokens: u64,
        incomplete: Option<Incomplete>,
        page_errors: Vec<PageError>,
        console: Vec<ConsoleMessage>,
    },
    Acted {
        navigation: Option<NavigationTarget>,
        reload: bool,
        page_errors: Vec<PageError>,
        target: Option<ActionTarget>,
    },
    PageOpened {
        tabs: u32,
        page_create_us: u32,
    },
    Fetch {
        request_id: u64,
        url: String,
        headers: Vec<(String, String)>,
        kind: String,
        defer: bool,
        method: NavigationMethod,
        body: Option<String>,
        content_type: Option<String>,
        parts: Vec<MultipartPart>,
    },
    WaitStepped {
        met: bool,
        check_error: Option<String>,
        url: String,
        title: String,
        generation: u64,
        page_errors: Vec<PageError>,
        console: Vec<ConsoleMessage>,
    },
    Read {
        url: String,
        title: String,
        generation: u64,
        content: String,
    },
    Screenshot {
        url: String,
        title: String,
        generation: u64,
        width: u32,
        height: u32,
        png: Vec<u8>,
        annotations: Vec<ScreenshotAnnotation>,
        highlight_box: Option<ScreenshotBox>,
        next_ref: u64,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FetchDelivery {
    pub request_id: u64,
    pub url: String,
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub error: Option<String>,
}
