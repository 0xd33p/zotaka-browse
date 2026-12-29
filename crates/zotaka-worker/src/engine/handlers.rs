use zotaka_js::ScriptSettings;
use zotaka_protocol::{ErrorCode, SnapshotOptions, WorkerResponse};

use super::{FetchCallback, WorkerEngine};
use crate::actor::ActorCommand;
use crate::actor::ActorEvent;

impl WorkerEngine {
    pub(super) fn navigate(
        &mut self,
        url: &str,
        body: &[u8],
        script_timeout_ms: u32,
        heap_max_bytes: u64,
        fetch: FetchCallback,
    ) -> WorkerResponse {
        let settings = ScriptSettings {
            timeout_ms: script_timeout_ms,
            heap_max_bytes,
        };
        let command = ActorCommand::Navigate {
            page: self.active,
            url: url.to_owned(),
            body: body.to_vec(),
            settings,
        };
        if self.actor.commands.send(command).is_err() {
            return WorkerResponse::Error {
                code: ErrorCode::Internal,
                message: "isolate thread unavailable".to_owned(),
            };
        }
        match self.wait_event(fetch) {
            ActorEvent::Navigated {
                result: Ok(outcome),
            } => WorkerResponse::Navigated {
                url: outcome.url,
                title: outcome.title,
                generation: outcome.generation,
                page_errors: outcome.page_errors,
                console: outcome.console,
            },
            ActorEvent::Navigated {
                result: Err(error), ..
            } => WorkerResponse::Error {
                code: error.code,
                message: error.message,
            },
            ActorEvent::Failed(message) => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message,
            },
            _ => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message: "unexpected isolate response to navigate".to_owned(),
            },
        }
    }

    pub(super) fn snapshot(
        &mut self,
        options: &SnapshotOptions,
        fetch: FetchCallback,
    ) -> WorkerResponse {
        let command = ActorCommand::Snapshot {
            page: self.active,
            options: options.clone(),
        };
        if self.actor.commands.send(command).is_err() {
            return WorkerResponse::Error {
                code: ErrorCode::Internal,
                message: "isolate thread unavailable".to_owned(),
            };
        }
        match self.wait_event(fetch) {
            ActorEvent::Snapshotted {
                result: Ok(outcome),
                ..
            } => WorkerResponse::Snapshot {
                url: outcome.url,
                title: outcome.title,
                generation: outcome.generation,
                text: outcome.text,
                page_errors: outcome.page_errors,
                console: outcome.console,
            },
            ActorEvent::Snapshotted {
                result: Err(error), ..
            } => WorkerResponse::Error {
                code: error.code,
                message: error.message,
            },
            ActorEvent::Failed(message) => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message,
            },
            _ => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message: "unexpected isolate response to snapshot".to_owned(),
            },
        }
    }

    pub(super) fn open_page(&mut self, fetch: FetchCallback) -> WorkerResponse {
        if self.actor.commands.send(ActorCommand::OpenPage).is_err() {
            return WorkerResponse::Error {
                code: ErrorCode::Internal,
                message: "isolate thread unavailable".to_owned(),
            };
        }
        match self.wait_event(fetch) {
            ActorEvent::PageOpened {
                tabs,
                page_create_us,
                snapshot_loaded,
            } => {
                self.pages = tabs as usize;
                self.active = self.pages.saturating_sub(1);
                self.page_create_us = Some(page_create_us);
                self.snapshot_loaded = snapshot_loaded;
                WorkerResponse::PageOpened {
                    tabs,
                    page_create_us,
                }
            }
            ActorEvent::Failed(message) => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message,
            },
            _ => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message: "unexpected isolate response to open page".to_owned(),
            },
        }
    }
}
