use zotaka_protocol::{ErrorCode, FetchDelivery, ReadExtract, WaitCheck, WorkerResponse};

use super::handlers::isolate_unavailable;
use super::{BridgeCallback, WorkerEngine};
use crate::actor::{ActorCommand, ActorEvent};

impl WorkerEngine {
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

    pub(super) fn screenshot(
        &mut self,
        annotate: bool,
        highlight_ref: Option<&str>,
        bridge: BridgeCallback,
    ) -> WorkerResponse {
        let command = ActorCommand::Screenshot {
            page: self.active,
            annotate,
            highlight_ref: highlight_ref.map(str::to_owned),
        };
        if !self.send_command(command) {
            return isolate_unavailable();
        }
        match self.wait_event(bridge) {
            ActorEvent::Screenshotted {
                result: Ok(outcome),
            } => WorkerResponse::Screenshot {
                url: outcome.url,
                title: outcome.title,
                generation: outcome.generation,
                width: outcome.width,
                height: outcome.height,
                png: outcome.png,
                annotations: outcome.annotations,
                highlight_box: outcome.highlight_box,
                next_ref: outcome.next_ref,
            },
            ActorEvent::Screenshotted { result: Err(error) } => WorkerResponse::Error {
                code: error.code,
                message: error.message,
            },
            ActorEvent::Failed(message) => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message,
            },
            _ => WorkerResponse::Error {
                code: ErrorCode::Internal,
                message: "unexpected isolate response to screenshot".to_owned(),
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
}
