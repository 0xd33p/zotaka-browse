mod legacy;
mod modern;
mod tools_call;

use std::path::PathBuf;

use serde_json::Value;

use crate::http::{HttpHeaders, HttpOutcome};
use crate::jsonrpc::{self, Message, Parsed};
use crate::tools::{Failure, ToolName};

pub const SERVER_NAME: &str = "zotaka-browse";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const LEGACY_VERSION: &str = "2025-11-25";
pub const LEGACY_VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
pub const MODERN_VERSION: &str = "2026-07-28";
pub const INSTRUCTIONS: &str = "Drive a Zotaka Browse Session through browser_snapshot, browser_act, browser_wait, browser_read, browser_find, and browser_screenshot.";

pub struct Config {
    pub socket_path: PathBuf,
    pub session: Option<String>,
    pub tools: Vec<ToolName>,
    pub http: Option<String>,
}

#[derive(Default, Clone)]
pub struct ConnState {
    pub protocol_version: Option<String>,
}

impl ConnState {
    pub fn initialized(&self) -> bool {
        self.protocol_version.is_some()
    }
}

pub struct WireResponse {
    pub status: u16,
    pub body: Value,
}

impl WireResponse {
    pub fn ok(body: Value) -> Self {
        Self { status: 200, body }
    }

    pub fn json(status: u16, body: Value) -> Self {
        Self { status, body }
    }
}

pub struct Server {
    config: Config,
    legacy_store: legacy::LegacyStore,
}

impl Server {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            legacy_store: legacy::LegacyStore::new(),
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn handle_stdio_line(&self, raw: &str, state: &mut ConnState) -> Option<Value> {
        match jsonrpc::parse(raw) {
            Parsed::Error { id, code, message } => Some(jsonrpc::error_response(
                id.unwrap_or(Value::Null),
                code,
                &message,
                None,
            )),
            Parsed::Message(Message::Notification) => None,
            Parsed::Message(Message::Request { id, method, params }) => {
                Some(self.handle_stdio_request(id, method, params, state))
            }
        }
    }

    pub fn handle_http_post(&self, raw: &str, headers: &HttpHeaders) -> HttpOutcome {
        match jsonrpc::parse(raw) {
            Parsed::Error { id, code, message } => HttpOutcome::json(
                400,
                jsonrpc::error_response(id.unwrap_or(Value::Null), code, &message, None),
            ),
            Parsed::Message(Message::Notification) => HttpOutcome::empty(202),
            Parsed::Message(Message::Request { id, method, params }) => {
                self.handle_http_request(id, method, params, headers)
            }
        }
    }

    pub fn handle_http_delete(&self, headers: &HttpHeaders) -> HttpOutcome {
        if headers.protocol_version.as_deref() == Some(MODERN_VERSION) {
            return HttpOutcome::empty(405);
        }
        match headers.mcp_session_id.as_deref() {
            Some(id) if self.legacy_store.remove(id) => HttpOutcome::empty(200),
            _ => HttpOutcome::empty(405),
        }
    }

    fn handle_stdio_request(
        &self,
        id: Value,
        method: String,
        params: Value,
        state: &mut ConnState,
    ) -> Value {
        if method == "initialize" {
            return match legacy::initialize(&params) {
                Ok((result, negotiated)) => {
                    state.protocol_version = Some(negotiated);
                    jsonrpc::result_response(id, result)
                }
                Err(failure) => jsonrpc::error_response(id, failure.code, &failure.message, None),
            };
        }
        if modern::detected(&method, &params, None) {
            modern::request(self, id, method, params, None, None).body
        } else {
            legacy::request(self, id, method, params, state, None, None).body
        }
    }

    fn handle_http_request(
        &self,
        id: Value,
        method: String,
        params: Value,
        headers: &HttpHeaders,
    ) -> HttpOutcome {
        if method == "initialize" {
            if let Some(version) = headers.protocol_version.as_deref()
                && !LEGACY_VERSIONS.contains(&version)
            {
                return HttpOutcome::json(
                    400,
                    jsonrpc::error_response(
                        id,
                        jsonrpc::INVALID_PARAMS,
                        &format!("Unsupported protocol version: {version}"),
                        Some(serde_json::json!({ "supported": LEGACY_VERSIONS })),
                    ),
                );
            }
            return match legacy::initialize(&params) {
                Ok((result, negotiated)) => {
                    let state = ConnState {
                        protocol_version: Some(negotiated),
                    };
                    let session_id = self.legacy_store.mint(&state);
                    HttpOutcome {
                        status: 200,
                        body: Some(jsonrpc::result_response(id, result)),
                        mint_session: Some(session_id),
                    }
                }
                Err(failure) => HttpOutcome::json(
                    200,
                    jsonrpc::error_response(id, failure.code, &failure.message, None),
                ),
            };
        }
        if modern::detected(&method, &params, Some(headers)) {
            let browser_session = headers.zotaka_session.clone();
            let response =
                modern::request(self, id, method, params, Some(headers), browser_session);
            return HttpOutcome::json(response.status, response.body);
        }
        let state = match self
            .legacy_store
            .state_for(headers.mcp_session_id.as_deref())
        {
            Ok(state) => state,
            Err(()) => {
                return HttpOutcome::json(
                    404,
                    jsonrpc::error_response(
                        id,
                        jsonrpc::INVALID_REQUEST,
                        "Unknown MCP session",
                        None,
                    ),
                );
            }
        };
        let state = state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let browser_session = headers.zotaka_session.clone();
        let response = legacy::request(
            self,
            id,
            method,
            params,
            &state,
            Some(headers),
            browser_session,
        );
        drop(state);
        HttpOutcome::json(response.status, response.body)
    }
}

pub(super) fn validate_list_params(params: &Value) -> Result<(), Failure> {
    match params {
        Value::Null | Value::Object(_) => Ok(()),
        _ => Err(Failure::new(
            jsonrpc::INVALID_PARAMS,
            "Invalid params: tools/list params must be an object",
        )),
    }
}
