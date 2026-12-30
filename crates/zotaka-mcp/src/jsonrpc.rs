use serde_json::{Map, Value, json};

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
pub const INTERNAL_ERROR: i64 = -32603;
pub const HEADER_MISMATCH: i64 = -32020;
pub const UNSUPPORTED_PROTOCOL_VERSION: i64 = -32022;

pub enum Message {
    Request {
        id: Value,
        method: String,
        params: Value,
    },
    Notification,
}

pub enum Parsed {
    Message(Message),
    Error {
        id: Option<Value>,
        code: i64,
        message: String,
    },
}

pub fn parse(raw: &str) -> Parsed {
    let value: Value = match serde_json::from_str(raw) {
        Ok(value) => value,
        Err(error) => {
            return Parsed::Error {
                id: None,
                code: PARSE_ERROR,
                message: format!("Parse error: {error}"),
            };
        }
    };
    let Value::Object(object) = value else {
        return invalid_request(None, "Invalid Request: expected a JSON object");
    };
    match object.get("jsonrpc") {
        Some(Value::String(version)) if version == "2.0" => {}
        _ => return invalid_request(None, "Invalid Request: jsonrpc must be \"2.0\""),
    }
    let request_id = match object.get("id") {
        None => None,
        Some(Value::String(_)) | Some(Value::Number(_)) => object.get("id").cloned(),
        Some(_) => {
            return invalid_request(None, "Invalid Request: id must be a string or number");
        }
    };
    let method = match object.get("method") {
        Some(Value::String(method)) if !method.is_empty() => method.clone(),
        _ => {
            return invalid_request(
                request_id,
                "Invalid Request: method must be a non-empty string",
            );
        }
    };
    let params = object.get("params").cloned().unwrap_or(Value::Null);
    match request_id {
        Some(id) => Parsed::Message(Message::Request { id, method, params }),
        None => Parsed::Message(Message::Notification),
    }
}

fn invalid_request(id: Option<Value>, message: &str) -> Parsed {
    Parsed::Error {
        id,
        code: INVALID_REQUEST,
        message: message.to_owned(),
    }
}

pub fn result_response(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    })
}

pub fn error_response(id: Value, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut error = Map::new();
    error.insert("code".to_owned(), json!(code));
    error.insert("message".to_owned(), json!(message));
    if let Some(data) = data {
        error.insert("data".to_owned(), data);
    }
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": Value::Object(error),
    })
}

pub fn encode_line(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| {
        error_response(
            Value::Null,
            INTERNAL_ERROR,
            "Internal error: failed to encode response",
            None,
        )
        .to_string()
    })
}
