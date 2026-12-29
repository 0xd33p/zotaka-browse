use zotaka_js::ScriptSettings;
use zotaka_protocol::{
    ErrorCode, FetchDelivery, ReadExtract, SnapshotOptions, WaitCheck, WorkerResponse,
};

use super::{BridgeCallback, WorkerEngine};
use crate::actor::ActorCommand;
use crate::actor::ActorEvent;

fn isolate_unavailable() -> WorkerResponse {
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
        script_timeout_ms: u32,
        heap_max_bytes: u64,
        ref_floor: u64,
        bridge: BridgeCallback,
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

    pub(super) fn wait_step(
        &mut self,
        check: &WaitCheck,
        deliveries: &[FetchDelivery],
        bridge: BridgeCallback,
    ) -> WorkerResponse {
        let command = ActorCommand::WaitStep {
            page: self.active,
            check: check.clone(),
            deliveries: deliveries.to_vec(),
        };
        if !self.send_command(command) {
            return isolate_unavailable();
        }
        match self.wait_event(bridge) {
            ActorEvent::WaitStepped {
                result: Ok(outcome),
            } => WorkerResponse::WaitStepped {
                met: outcome.met,
                check_error: outcome.check_error,
                url: outcome.url,
                title: outcome.title,
                generation: outcome.generation,
                page_errors: outcome.page_errors,
                console: outcome.console,
            },
            ActorEvent::WaitStepped { result: Err(error) } => WorkerResponse::Error {
                code: error.code,
                message: error.message,
            },
            ActorEvent::Failed(message) => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message,
            },
            _ => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message: "unexpected isolate response to wait step".to_owned(),
            },
        }
    }

    pub(super) fn read(&mut self, extract: ReadExtract, bridge: BridgeCallback) -> WorkerResponse {
        let command = ActorCommand::Read {
            page: self.active,
            extract,
        };
        if !self.send_command(command) {
            return isolate_unavailable();
        }
        match self.wait_event(bridge) {
            ActorEvent::Read {
                result: Ok(outcome),
            } => WorkerResponse::Read {
                url: outcome.url,
                title: outcome.title,
                generation: outcome.generation,
                content: outcome.content,
            },
            ActorEvent::Read { result: Err(error) } => WorkerResponse::Error {
                code: error.code,
                message: error.message,
            },
            ActorEvent::Failed(message) => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message,
            },
            _ => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message: "unexpected isolate response to read".to_owned(),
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
