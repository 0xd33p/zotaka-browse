use std::sync::{Arc, Mutex};

use serde_json::json;
use zotaka_protocol::Response;

use crate::daemon::Daemon;
use crate::session::Session;

impl Daemon {
    pub fn handle_daemon_status(&self) -> Response {
        let pool = self.pool.snapshot();
        let metrics = self.metrics.snapshot();
        let sessions: Vec<(String, Arc<Mutex<Session>>)> = {
            let map = self.lock_sessions();
            map.iter()
                .map(|(id, arc)| (id.clone(), Arc::clone(arc)))
                .collect()
        };
        let mut session_summaries = Vec::new();
        for (id, arc) in sessions {
            let summary = match arc.try_lock() {
                Ok(session) => json!({
                    "session": id,
                    "worker_pid": session.worker.as_ref().map(|worker| worker.pid()),
                    "start": session.start.map(|kind| kind.as_str()),
                    "tabs": session.tabs,
                    "generation": session.generation,
                    "revision": session.revision,
                    "url": session.url,
                    "title": session.title,
                }),
                Err(_) => json!({ "session": id }),
            };
            session_summaries.push(summary);
        }
        session_summaries.sort_by(|left, right| {
            let left = left["session"].as_str().unwrap_or_default();
            let right = right["session"].as_str().unwrap_or_default();
            left.cmp(right)
        });
        let payload = json!({
            "posture": &self.posture,
            "pool": &pool,
            "metrics": &metrics,
            "sessions": session_summaries,
            "warnings": self.warnings(),
            "quotas": {
                "max_tabs": self.config.max_tabs,
                "idle_timeout_ms": self.config.idle_timeout_ms(),
                "memory_max_bytes": self.config.memory_max_bytes,
                "disk_max_bytes": self.config.disk_max_bytes,
                "upload_max_file_bytes": self.config.upload_max_file_bytes,
                "max_request_body_bytes": self.config.max_request_body_bytes,
                "pids_max": self.config.pids_max,
                "settle_quiet_ms": self.config.settle_quiet.as_millis() as u64,
                "settle_timeout_ms": self.config.settle_timeout.as_millis() as u64,
                "retry_after_seconds": self.config.retry_after_seconds,
                "state_dir": self.state_dir().map(|path| path.to_string_lossy().into_owned()),
            },
        });
        Response::success(&payload)
    }
}
