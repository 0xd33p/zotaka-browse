use v8::{FunctionCallbackArguments, ReturnValue, Value};
use zotaka_protocol::{MultipartPart, MultipartValue, NavigationMethod, decode_text, header_value};

use super::string_arg;
use crate::host::{FetchOutcome, WebRequest, with_host};
use crate::isolate::errors::{set_bool_property, set_string_property};

pub(super) fn fetch_request(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let url = string_arg(scope, &args, 0);
    let headers = parse_headers(scope, &args);
    let kind_arg = args.get(2);
    let kind = if kind_arg.is_string() {
        kind_arg.to_rust_string_lossy(scope)
    } else {
        "fetch".to_owned()
    };
    let request_arg = args.get(3);
    let request_json = if request_arg.is_string() {
        request_arg.to_rust_string_lossy(scope)
    } else {
        String::new()
    };
    let result = match parse_request(&url, headers, kind, &request_json) {
        Ok(request) => with_host(|host| host.web_fetch(request)),
        Err(message) => FetchOutcome::Failed(message),
    };
    let object = v8::Object::new(scope);
    match result {
        FetchOutcome::Pending(request_id) => {
            set_bool_property(scope, object, "pending", true);
            let id_key = v8::String::new(scope, "id").expect("id key");
            let id = v8::Number::new(scope, request_id as f64);
            let _ = object.create_data_property(scope, id_key.into(), id.into());
        }
        FetchOutcome::Ready(resource) => {
            set_bool_property(scope, object, "failed", false);
            set_string_property(scope, object, "url", &resource.url);
            let status_key = v8::String::new(scope, "status").expect("status key");
            let status = v8::Integer::new_from_unsigned(scope, u32::from(resource.status));
            let _ = object.create_data_property(scope, status_key.into(), status.into());
            set_string_property(scope, object, "statusText", &resource.status_text);
            set_string_property(
                scope,
                object,
                "body",
                &decode_text(
                    &resource.body,
                    header_value(&resource.headers, "content-type"),
                ),
            );
            let headers_array = v8::Array::new(scope, resource.headers.len() as i32);
            for (index, (name, value)) in resource.headers.iter().enumerate() {
                let pair = v8::Array::new(scope, 2);
                let name_value = v8::String::new(scope, name).expect("header name");
                let value_value = v8::String::new(scope, value).expect("header value");
                pair.set_index(scope, 0, name_value.into());
                pair.set_index(scope, 1, value_value.into());
                headers_array.set_index(scope, index as u32, pair.into());
            }
            let headers_key = v8::String::new(scope, "headers").expect("headers key");
            let _ = object.create_data_property(scope, headers_key.into(), headers_array.into());
        }
        FetchOutcome::Failed(message) => {
            set_bool_property(scope, object, "failed", true);
            set_string_property(scope, object, "error", &message);
        }
    }
    rv.set(object.into());
}

fn parse_request(
    url: &str,
    headers: Vec<(String, String)>,
    kind: String,
    raw: &str,
) -> Result<WebRequest, String> {
    let mut method = NavigationMethod::Get;
    let mut body = None;
    let mut content_type = None;
    let mut parts = Vec::new();
    if !raw.trim().is_empty() {
        let value: serde_json::Value =
            serde_json::from_str(raw).map_err(|_| "invalid fetch request options".to_owned())?;
        let method_name = value
            .get("method")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("GET");
        method = if method_name.eq_ignore_ascii_case("GET") {
            NavigationMethod::Get
        } else if method_name.eq_ignore_ascii_case("POST") {
            NavigationMethod::Post
        } else {
            return Err(format!("unsupported request method: {method_name}"));
        };
        body = value
            .get("text")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        content_type = value
            .get("contentType")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        if let Some(entries) = value.get("multipart").and_then(serde_json::Value::as_array) {
            for entry in entries {
                parts.push(parse_part(entry)?);
            }
        }
    }
    Ok(WebRequest {
        url: url.to_owned(),
        headers,
        kind,
        defer: false,
        method,
        body,
        content_type,
        parts,
    })
}

fn parse_part(entry: &serde_json::Value) -> Result<MultipartPart, String> {
    let name = entry
        .get("name")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "multipart part is missing a name".to_owned())?
        .to_owned();
    let value = match entry.get("kind").and_then(serde_json::Value::as_str) {
        Some("text") => MultipartValue::Text(
            entry
                .get("value")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        ),
        Some("file") => MultipartValue::File {
            id: entry
                .get("id")
                .and_then(serde_json::Value::as_u64)
                .ok_or_else(|| "multipart file part is missing an id".to_owned())?,
        },
        _ => return Err("multipart part has an unknown kind".to_owned()),
    };
    Ok(MultipartPart { name, value })
}

fn parse_headers(scope: &v8::PinScope, args: &FunctionCallbackArguments) -> Vec<(String, String)> {
    let value = args.get(1);
    let Ok(array) = v8::Local::<v8::Array>::try_from(value) else {
        return Vec::new();
    };
    let mut headers = Vec::new();
    for index in 0..array.length() {
        let Some(item) = array.get_index(scope, index) else {
            continue;
        };
        let Ok(pair) = v8::Local::<v8::Array>::try_from(item) else {
            continue;
        };
        if pair.length() < 2 {
            continue;
        }
        let name = pair
            .get_index(scope, 0)
            .map(|value| value.to_rust_string_lossy(scope));
        let value = pair
            .get_index(scope, 1)
            .map(|value| value.to_rust_string_lossy(scope));
        if let (Some(name), Some(value)) = (name, value) {
            headers.push((name, value));
        }
    }
    headers
}
