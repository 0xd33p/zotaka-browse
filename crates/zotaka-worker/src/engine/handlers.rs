use zotaka_js::ScriptSettings;
use zotaka_protocol::{ErrorCode, SnapshotOptions, WorkerResponse};

use super::{BridgeCallback, WorkerEngine};
use crate::actor::ActorCommand;
use crate::actor::ActorEvent;

pub(super) fn isolate_unavailable() -> WorkerResponse {
    WorkerResponse::Error {
        code: ErrorCode::Internal,
        message: "isolate thread unavailable".to_owned(),
    }
}

impl WorkerEngine {
    pub(super) fn navigate(
        &mut self,
        url: &str,
        body: &[u8],
        content_type: Option<&str>,
        settings: ScriptSettings,
        ref_floor: u64,
        bridge: BridgeCallback,
    ) -> WorkerResponse {
        let command = ActorCommand::Navigate {
            page: self.active,
            url: url.to_owned(),
            body: body.to_vec(),
            content_type: content_type.map(str::to_owned),
            settings,
            ref_floor,
        };
        if !self.send_command(command) {
            return isolate_unavailable();
        }
        match self.wait_event(bridge) {
            ActorEvent::Navigated {
                result: Ok(outcome),
            } => WorkerResponse::Navigated {
                url: outcome.url,
                title: outcome.title,
                generation: outcome.generation,
                page_errors: outcome.page_errors,
                console: outcome.console,
                reload: outcome.reload,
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
        bridge: BridgeCallback,
    ) -> WorkerResponse {
        let command = ActorCommand::Snapshot {
            page: self.active,
            options: options.clone(),
        };
        if !self.send_command(command) {
            return isolate_unavailable();
        }
        match self.wait_event(bridge) {
            ActorEvent::Snapshotted {
                result: Ok(outcome),
                ..
            } => WorkerResponse::Snapshot {
                url: outcome.url,
                title: outcome.title,
                generation: outcome.generation,
                text: outcome.text,
                tree: outcome.tree,
                next_ref: outcome.refs_next,
                truncated: outcome.truncated,
                estimated_tokens: outcome.estimated_tokens,
                incomplete: outcome.incomplete,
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

    pub(super) fn act(
        &mut self,
        op: &str,
        reference: Option<&str>,
        args: &str,
        bridge: BridgeCallback,
    ) -> WorkerResponse {
        let command = ActorCommand::Act {
            page: self.active,
            op: op.to_owned(),
            reference: reference.map(str::to_owned),
            args: args.to_owned(),
        };
        if !self.send_command(command) {
            return isolate_unavailable();
        }
        match self.wait_event(bridge) {
            ActorEvent::Acted {
                result: Ok(outcome),
            } => WorkerResponse::Acted {
                navigation: outcome.navigation,
                reload: outcome.reload,
                page_errors: outcome.page_errors,
                target: outcome.target,
            },
            ActorEvent::Acted { result: Err(error) } => WorkerResponse::Error {
                code: error.code,
                message: error.message,
            },
            ActorEvent::Failed(message) => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message,
            },
            _ => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message: "unexpected isolate response to action".to_owned(),
            },
        }
    }

    pub(super) fn open_page(&mut self, bridge: BridgeCallback) -> WorkerResponse {
        if !self.send_command(ActorCommand::OpenPage) {
            return isolate_unavailable();
        }
        match self.wait_event(bridge) {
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
