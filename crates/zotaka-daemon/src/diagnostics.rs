use std::collections::VecDeque;
use std::time::Instant;

use zotaka_protocol::{
    ConsoleEntry, ConsoleLevel, ConsoleMessage, DownloadRecord, NetworkRequest, SessionEvent,
};

pub const CONSOLE_RETENTION: usize = 100;
pub const NETWORK_RETENTION: usize = 100;
pub const DOWNLOAD_RETENTION: usize = 20;
pub const OBSERVE_EVENT_RETENTION: usize = 200;
pub const OBSERVE_REVISION_RETENTION: usize = 50;

#[derive(Debug, Default)]
pub struct Diagnostics {
    pub console: VecDeque<ConsoleEntry>,
    pub network: VecDeque<NetworkRequest>,
    pub downloads: VecDeque<DownloadRecord>,
    next_console_id: u64,
    next_network_id: u64,
    next_download_id: u64,
    console_generation: u64,
    console_seen: usize,
}

pub struct NetworkDraft {
    pub url: String,
    pub method: String,
    pub kind: String,
    pub status: u16,
    pub bytes: u64,
    pub started_ms: u64,
    pub duration_ms: u64,
    pub error: Option<String>,
}

pub struct DownloadDraft {
    pub url: String,
    pub filename: String,
    pub status: u16,
    pub bytes: u64,
    pub started_ms: u64,
    pub duration_ms: u64,
}

impl Diagnostics {
    pub fn record_console(
        &mut self,
        generation: u64,
        messages: &[ConsoleMessage],
        at_ms: u64,
    ) -> Vec<SessionEvent> {
        if self.console_generation != generation {
            self.console_generation = generation;
            self.console_seen = 0;
        }
        let mut events = Vec::new();
        for message in messages.iter().skip(self.console_seen) {
            self.next_console_id += 1;
            let entry = ConsoleEntry {
                id: self.next_console_id,
                level: message.level,
                message: message.message.clone(),
                at_ms,
            };
            self.console.push_back(entry.clone());
            while self.console.len() > CONSOLE_RETENTION {
                self.console.pop_front();
            }
            events.push(SessionEvent::Console {
                revision: 0,
                id: entry.id,
                level: entry.level,
                message: entry.message,
                at_ms: entry.at_ms,
            });
        }
        self.console_seen = self.console_seen.max(messages.len());
        events
    }

    pub fn record_network(&mut self, draft: NetworkDraft) -> NetworkRequest {
        self.next_network_id += 1;
        let record = NetworkRequest {
            id: self.next_network_id,
            url: draft.url,
            method: draft.method,
            kind: draft.kind,
            status: draft.status,
            bytes: draft.bytes,
            started_ms: draft.started_ms,
            duration_ms: draft.duration_ms,
            error: draft.error,
        };
        self.network.push_back(record.clone());
        while self.network.len() > NETWORK_RETENTION {
            self.network.pop_front();
        }
        record
    }

    pub fn record_download(&mut self, draft: DownloadDraft) -> DownloadRecord {
        self.next_download_id += 1;
        let record = DownloadRecord {
            id: self.next_download_id,
            url: draft.url,
            filename: draft.filename,
            status: draft.status,
            bytes: draft.bytes,
            started_ms: draft.started_ms,
            duration_ms: draft.duration_ms,
        };
        self.downloads.push_back(record.clone());
        while self.downloads.len() > DOWNLOAD_RETENTION {
            self.downloads.pop_front();
        }
        record
    }
}

pub fn elapsed_ms(origin: Instant, at: Instant) -> u64 {
    at.saturating_duration_since(origin).as_millis() as u64
}

pub fn network_event(record: &NetworkRequest) -> SessionEvent {
    SessionEvent::Network {
        revision: 0,
        id: record.id,
        url: record.url.clone(),
        method: record.method.clone(),
        kind: record.kind.clone(),
        status: record.status,
        bytes: record.bytes,
        started_ms: record.started_ms,
        duration_ms: record.duration_ms,
    }
}

pub fn console_level_name(level: ConsoleLevel) -> &'static str {
    match level {
        ConsoleLevel::Log => "log",
        ConsoleLevel::Info => "info",
        ConsoleLevel::Warn => "warn",
        ConsoleLevel::Error => "error",
        ConsoleLevel::Debug => "debug",
    }
}
