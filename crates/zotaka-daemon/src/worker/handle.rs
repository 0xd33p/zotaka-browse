use std::io::BufReader;
use std::os::unix::net::UnixStream;

use zotaka_protocol::worker_frame::{FrameError, read_frame, write_frame};
use zotaka_protocol::{ErrorCode, SessionReply, WorkerReady, WorkerRequest, WorkerResponse};

use super::bridge::{BridgeCall, BridgeCallback, BridgeReply, FetchReply};
use super::lifecycle::describe_status;
use crate::cgroup::{CgroupLeaf, CgroupRoot};
use crate::config::DaemonConfig;
use crate::sandbox::{RawSpawn, reap_child, spawn_worker};

pub enum WorkerCallError {
    Crashed { oom: bool, detail: String },
    Malformed { detail: String },
    Worker { code: ErrorCode, message: String },
}

pub struct WorkerHandle {
    pub(super) pid: i32,
    writer: UnixStream,
    reader: BufReader<UnixStream>,
    ready: WorkerReady,
    pub(super) cgroup: Option<CgroupLeaf>,
    pub(super) finished: bool,
}

impl WorkerHandle {
    pub fn spawn(
        config: &DaemonConfig,
        cgroup_root: Option<&CgroupRoot>,
        namespaces: bool,
    ) -> Result<Self, String> {
        let raw = spawn_worker(config, cgroup_root, namespaces)?;
        Ok(Self::from_spawn(raw))
    }

    fn from_spawn(raw: RawSpawn) -> Self {
        Self {
            pid: raw.pid,
            writer: raw.writer,
            reader: raw.reader,
            ready: raw.ready,
            cgroup: raw.cgroup,
            finished: false,
        }
    }

    pub fn pid(&self) -> i32 {
        self.pid
    }

    pub fn ready(&self) -> &WorkerReady {
        &self.ready
    }

    pub fn cgroup_path(&self) -> Option<String> {
        self.cgroup
            .as_ref()
            .map(|leaf| leaf.path().to_string_lossy().into_owned())
    }

    pub fn call(
        &mut self,
        request: &WorkerRequest,
        bridge: &mut BridgeCallback<'_>,
    ) -> Result<WorkerResponse, WorkerCallError> {
        if let Err(error) = write_frame(&mut self.writer, request) {
            let crash = self.finish_crash();
            return Err(WorkerCallError::Crashed {
                oom: crash.oom,
                detail: format!("{}: {}", error.message(), crash.summary),
            });
        }
        loop {
            match read_frame::<_, WorkerResponse>(&mut self.reader) {
                Ok(WorkerResponse::Fetch {
                    request_id,
                    url,
                    headers,
                    kind,
                    defer,
                    method,
                    body,
                    content_type,
                    parts,
                }) => {
                    let reply = match bridge(BridgeCall::Fetch {
                        request_id,
                        url,
                        headers,
                        kind,
                        defer,
                        method,
                        body,
                        content_type,
                        parts,
                    }) {
                        BridgeReply::Fetch(FetchReply::Ready(resource)) => {
                            WorkerRequest::FetchResult {
                                request_id,
                                url: resource.url,
                                status: resource.status,
                                status_text: resource.status_text,
                                headers: resource.headers,
                                body: resource.body,
                                error: None,
                                pending: false,
                            }
                        }
                        BridgeReply::Fetch(FetchReply::Pending) => WorkerRequest::FetchResult {
                            request_id,
                            url: String::new(),
                            status: 0,
                            status_text: String::new(),
                            headers: Vec::new(),
                            body: Vec::new(),
                            error: None,
                            pending: true,
                        },
                        BridgeReply::Fetch(FetchReply::Failed(message)) => {
                            WorkerRequest::FetchResult {
                                request_id,
                                url: String::new(),
                                status: 0,
                                status_text: String::new(),
                                headers: Vec::new(),
                                body: Vec::new(),
                                error: Some(message),
                                pending: false,
                            }
                        }
                        BridgeReply::Session(_) => WorkerRequest::FetchResult {
                            request_id,
                            url: String::new(),
                            status: 0,
                            status_text: String::new(),
                            headers: Vec::new(),
                            body: Vec::new(),
                            error: Some("unexpected session reply to fetch".to_owned()),
                            pending: false,
                        },
                    };
                    if let Err(error) = write_frame(&mut self.writer, &reply) {
                        let crash = self.finish_crash();
                        return Err(WorkerCallError::Crashed {
                            oom: crash.oom,
                            detail: format!("{}: {}", error.message(), crash.summary),
                        });
                    }
                }
                Ok(WorkerResponse::Session { request_id, op }) => {
                    let reply = match bridge(BridgeCall::Session(op)) {
                        BridgeReply::Session(reply) => {
                            WorkerRequest::SessionResult { request_id, reply }
                        }
                        BridgeReply::Fetch(_) => WorkerRequest::SessionResult {
                            request_id,
                            reply: SessionReply::Error(
                                "unexpected fetch reply to session".to_owned(),
                            ),
                        },
                    };
                    if let Err(error) = write_frame(&mut self.writer, &reply) {
                        let crash = self.finish_crash();
                        return Err(WorkerCallError::Crashed {
                            oom: crash.oom,
                            detail: format!("{}: {}", error.message(), crash.summary),
                        });
                    }
                }
                Ok(WorkerResponse::Error { code, message }) => {
                    return Err(WorkerCallError::Worker { code, message });
                }
                Ok(response) => return Ok(response),
                Err(FrameError::Io) => {
                    let crash = self.finish_crash();
                    return Err(WorkerCallError::Crashed {
                        oom: crash.oom,
                        detail: crash.summary,
                    });
                }
                Err(error) => {
                    let crash = self.finish_crash();
                    return Err(WorkerCallError::Malformed {
                        detail: format!("{}: {}", error.message(), crash.summary),
                    });
                }
            }
        }
    }

    fn finish_crash(&mut self) -> CrashDetail {
        if self.finished {
            return CrashDetail {
                oom: false,
                summary: "worker already stopped".to_owned(),
            };
        }
        let mut status = 0;
        let waited = unsafe { libc::waitpid(self.pid, &mut status, libc::WNOHANG) };
        let summary = if waited == 0 {
            unsafe {
                libc::kill(self.pid, libc::SIGKILL);
            }
            reap_child(self.pid);
            "worker stopped responding and was killed".to_owned()
        } else if waited == self.pid {
            describe_status(status)
        } else {
            "worker status unknown".to_owned()
        };
        let oom = self
            .cgroup
            .as_ref()
            .map(|leaf| leaf.oom_kills() > 0)
            .unwrap_or(false);
        if let Some(leaf) = self.cgroup.take() {
            leaf.remove();
        }
        self.finished = true;
        CrashDetail { oom, summary }
    }
}

struct CrashDetail {
    oom: bool,
    summary: String,
}
