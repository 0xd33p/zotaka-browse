use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::{Value, json};

use super::{
    ConnState, HttpHeaders, INSTRUCTIONS, LEGACY_VERSION, LEGACY_VERSIONS, SERVER_NAME, Server,
    VERSION, WireResponse, validate_list_params,
};
use crate::jsonrpc::{self, INVALID_PARAMS, METHOD_NOT_FOUND};
use crate::tools::{self, Failure};

const MAX_SESSIONS: usize = 1024;
static NEXT_FALLBACK_ID: AtomicU64 = AtomicU64::new(0);

pub struct LegacyStore {
    anonymous: Arc<Mutex<ConnState>>,
    sessions: Mutex<Sessions>,
}

#[derive(Default)]
struct Sessions {
    by_id: HashMap<String, Arc<Mutex<ConnState>>>,
    order: VecDeque<String>,
}

impl LegacyStore {
    pub fn new() -> Self {
        Self {
            anonymous: Arc::new(Mutex::new(ConnState::default())),
            sessions: Mutex::new(Sessions::default()),
        }
    }

    pub fn state_for(&self, id: Option<&str>) -> Result<Arc<Mutex<ConnState>>, ()> {
        match id {
            None => Ok(Arc::clone(&self.anonymous)),
            Some(id) => lock(&self.sessions).by_id.get(id).cloned().ok_or(()),
        }
    }

    pub fn mint(&self, state: &ConnState) -> String {
        let id = new_session_id();
        let entry = Arc::new(Mutex::new(state.clone()));
        let anonymous = Arc::clone(&self.anonymous);
        {
            let mut sessions = lock(&self.sessions);
            sessions.by_id.insert(id.clone(), entry);
            sessions.order.push_back(id.clone());
            while sessions.order.len() > MAX_SESSIONS {
                if let Some(oldest) = sessions.order.pop_front() {
                    sessions.by_id.remove(&oldest);
                }
            }
        }
        *lock(&anonymous) = state.clone();
        id
    }

    pub fn remove(&self, id: &str) -> bool {
        let mut sessions = lock(&self.sessions);
        let removed = sessions.by_id.remove(id).is_some();
        if removed {
            sessions.order.retain(|entry| entry != id);
        }
        removed
    }
}

pub fn initialize(params: &Value) -> Result<(Value, String), Failure> {
    let Some(object) = params.as_object() else {
        return Err(Failure::new(
            INVALID_PARAMS,
            "Invalid params: initialize requires an object",
        ));
    };
    let Some(Value::String(requested)) = object.get("protocolVersion") else {
        return Err(Failure::new(
            INVALID_PARAMS,
            "Invalid params: initialize requires protocolVersion",
        ));
    };
    let negotiated = if LEGACY_VERSIONS.contains(&requested.as_str()) {
        requested.clone()
    } else {
        LEGACY_VERSION.to_owned()
    };
    let result = json!({
        "protocolVersion": negotiated,
        "capabilities": {
            "tools": {}
        },
        "serverInfo": {
            "name": SERVER_NAME,
            "version": VERSION
        },
        "instructions": INSTRUCTIONS
    });
    Ok((result, negotiated))
}

pub fn request(
    server: &Server,
    id: Value,
    method: String,
    params: Value,
    state: &ConnState,
    headers: Option<&HttpHeaders>,
    browser_session: Option<String>,
) -> WireResponse {
    if let Some(version) = headers.and_then(|headers| headers.protocol_version.as_deref())
        && !LEGACY_VERSIONS.contains(&version)
    {
        return WireResponse::json(
            400,
            jsonrpc::error_response(
                id,
                INVALID_PARAMS,
                &format!("Unsupported protocol version: {version}"),
                Some(json!({ "supported": LEGACY_VERSIONS })),
            ),
        );
    }
    if method == "ping" {
        return WireResponse::ok(jsonrpc::result_response(id, json!({})));
    }
    if !state.initialized() {
        return WireResponse::ok(jsonrpc::error_response(
            id,
            INVALID_PARAMS,
            "Server not initialized",
            None,
        ));
    }
    match method.as_str() {
        "tools/list" => match validate_list_params(&params) {
            Ok(()) => WireResponse::ok(jsonrpc::result_response(
                id,
                json!({ "tools": tools::definitions(&server.config().tools) }),
            )),
            Err(failure) => failure_response(id, failure),
        },
        "tools/call" => match super::tools_call::call_tool(server, &params, browser_session) {
            Ok(result) => WireResponse::ok(jsonrpc::result_response(id, result)),
            Err(failure) => failure_response(id, failure),
        },
        other => WireResponse::ok(jsonrpc::error_response(
            id,
            METHOD_NOT_FOUND,
            &format!("Method not found: {other}"),
            None,
        )),
    }
}

fn failure_response(id: Value, failure: Failure) -> WireResponse {
    WireResponse::ok(jsonrpc::error_response(
        id,
        failure.code,
        &failure.message,
        None,
    ))
}

fn new_session_id() -> String {
    let mut bytes = [0u8; 16];
    if let Ok(mut file) = std::fs::File::open("/dev/urandom")
        && file.read_exact(&mut bytes).is_ok()
    {
        return bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    }
    let counter = NEXT_FALLBACK_ID.fetch_add(1, Ordering::SeqCst);
    format!("zotaka-{:x}-{counter:x}", std::process::id())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
