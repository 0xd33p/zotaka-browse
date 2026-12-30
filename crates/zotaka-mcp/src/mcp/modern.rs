use base64::Engine as _;
use serde_json::{Map, Value, json};

use super::{
    HttpHeaders, INSTRUCTIONS, MODERN_VERSION, SERVER_NAME, Server, VERSION, WireResponse,
    validate_list_params,
};
use crate::jsonrpc::{
    self, HEADER_MISMATCH, INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND,
    UNSUPPORTED_PROTOCOL_VERSION,
};
use crate::tools::{self, Failure};

const META_VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const META_CAPABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
const META_SERVER_INFO_KEY: &str = "io.modelcontextprotocol/serverInfo";

pub fn detected(method: &str, params: &Value, headers: Option<&HttpHeaders>) -> bool {
    if method == "initialize" {
        return false;
    }
    if params
        .get("_meta")
        .and_then(Value::as_object)
        .is_some_and(|meta| meta.contains_key(META_VERSION_KEY))
    {
        return true;
    }
    headers.and_then(|headers| headers.protocol_version.as_deref()) == Some(MODERN_VERSION)
}

pub fn request(
    server: &Server,
    id: Value,
    method: String,
    params: Value,
    headers: Option<&HttpHeaders>,
    browser_session: Option<String>,
) -> WireResponse {
    let http = headers.is_some();
    let Some(meta) = params.get("_meta").and_then(Value::as_object) else {
        return fail(
            http,
            &id,
            INVALID_PARAMS,
            "Invalid params: missing _meta",
            None,
        );
    };
    let Some(body_version) = meta.get(META_VERSION_KEY).and_then(Value::as_str) else {
        return fail(
            http,
            &id,
            INVALID_PARAMS,
            format!("Invalid params: missing {META_VERSION_KEY}"),
            None,
        );
    };
    if let Some(headers) = headers {
        let Some(header_version) = headers.protocol_version.as_deref() else {
            return fail(
                http,
                &id,
                HEADER_MISMATCH,
                "Header mismatch: missing MCP-Protocol-Version header",
                None,
            );
        };
        if header_version != body_version {
            return fail(
                http,
                &id,
                HEADER_MISMATCH,
                format!(
                    "Header mismatch: MCP-Protocol-Version header '{header_version}' does not match body value '{body_version}'"
                ),
                None,
            );
        }
    }
    if body_version != MODERN_VERSION {
        return fail(
            http,
            &id,
            UNSUPPORTED_PROTOCOL_VERSION,
            "Unsupported protocol version",
            Some(json!({ "supported": [MODERN_VERSION], "requested": body_version })),
        );
    }
    if !meta
        .get(META_CAPABILITIES_KEY)
        .is_some_and(Value::is_object)
    {
        return fail(
            http,
            &id,
            INVALID_PARAMS,
            format!("Invalid params: missing {META_CAPABILITIES_KEY}"),
            None,
        );
    }
    if let Some(headers) = headers {
        let Some(header_method) = headers.mcp_method.as_deref() else {
            return fail(
                http,
                &id,
                HEADER_MISMATCH,
                "Header mismatch: missing Mcp-Method header",
                None,
            );
        };
        if header_method != method {
            return fail(
                http,
                &id,
                HEADER_MISMATCH,
                format!(
                    "Header mismatch: Mcp-Method header '{header_method}' does not match body value '{method}'"
                ),
                None,
            );
        }
        if method == "tools/call" {
            let Some(header_name) = headers.mcp_name.as_deref() else {
                return fail(
                    http,
                    &id,
                    HEADER_MISMATCH,
                    "Header mismatch: missing Mcp-Name header",
                    None,
                );
            };
            let decoded = decode_header_value(header_name);
            let body_name = params.get("name").and_then(Value::as_str).unwrap_or("");
            if decoded != body_name {
                return fail(
                    http,
                    &id,
                    HEADER_MISMATCH,
                    format!(
                        "Header mismatch: Mcp-Name header value '{decoded}' does not match body value '{body_name}'"
                    ),
                    None,
                );
            }
        }
    }
    let result = match method.as_str() {
        "server/discover" => json!({
            "supportedVersions": [MODERN_VERSION],
            "capabilities": {
                "tools": {}
            },
            "instructions": INSTRUCTIONS
        }),
        "ping" => json!({}),
        "tools/list" => match validate_list_params(&params) {
            Ok(()) => json!({ "tools": tools::definitions(&server.config().tools) }),
            Err(failure) => return rpc_failure(http, &id, failure),
        },
        "tools/call" => match super::tools_call::call_tool(server, &params, browser_session) {
            Ok(result) => result,
            Err(failure) => return rpc_failure(http, &id, failure),
        },
        other => {
            return fail(
                http,
                &id,
                METHOD_NOT_FOUND,
                format!("Method not found: {other}"),
                None,
            );
        }
    };
    WireResponse::ok(jsonrpc::result_response(id, decorate(result)))
}

fn decorate(result: Value) -> Value {
    let mut object = match result {
        Value::Object(map) => map,
        other => {
            let mut map = Map::new();
            map.insert("value".to_owned(), other);
            map
        }
    };
    object.insert("resultType".to_owned(), json!("complete"));
    let mut meta = Map::new();
    meta.insert(
        META_SERVER_INFO_KEY.to_owned(),
        json!({ "name": SERVER_NAME, "version": VERSION }),
    );
    object.insert("_meta".to_owned(), Value::Object(meta));
    Value::Object(object)
}

fn decode_header_value(value: &str) -> String {
    if let Some(rest) = value.strip_prefix("=?base64?")
        && let Some(encoded) = rest.strip_suffix("?=")
        && let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(encoded.as_bytes())
        && let Ok(text) = String::from_utf8(bytes)
    {
        return text;
    }
    value.to_owned()
}

fn fail(
    http: bool,
    id: &Value,
    code: i64,
    message: impl Into<String>,
    data: Option<Value>,
) -> WireResponse {
    WireResponse::json(
        modern_status(http, code),
        jsonrpc::error_response(id.clone(), code, &message.into(), data),
    )
}

fn rpc_failure(http: bool, id: &Value, failure: Failure) -> WireResponse {
    fail(http, id, failure.code, failure.message, None)
}

fn modern_status(http: bool, code: i64) -> u16 {
    if !http {
        return 200;
    }
    match code {
        METHOD_NOT_FOUND => 404,
        INTERNAL_ERROR => 500,
        _ => 400,
    }
}
