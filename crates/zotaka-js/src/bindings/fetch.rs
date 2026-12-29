use url::Url;
use v8::{FunctionCallbackArguments, ReturnValue, Value};

use super::{string_arg, throw_error};
use crate::host::with_host;

pub(super) fn fetch_request(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let url = string_arg(scope, &args, 0);
    let headers = parse_headers(scope, &args);
    let result = with_host(|host| host.web_fetch(&url, &headers));
    let object = v8::Object::new(scope);
    match result {
        Ok(resource) => {
            set_bool(scope, object, "failed", false);
            set_string(scope, object, "url", &resource.url);
            let status_key = v8::String::new(scope, "status").expect("status key");
            let status = v8::Integer::new_from_unsigned(scope, u32::from(resource.status));
            let _ = object.create_data_property(scope, status_key.into(), status.into());
            set_string(scope, object, "statusText", &resource.status_text);
            set_string(
                scope,
                object,
                "body",
                &String::from_utf8_lossy(&resource.body),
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
        Err(message) => {
            set_bool(scope, object, "failed", true);
            set_string(scope, object, "error", &message);
        }
    }
    rv.set(object.into());
}

pub(super) fn resolve_url(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let reference = string_arg(scope, &args, 0);
    let resolved = with_host(|host| {
        let page_url = host.page.borrow().url().to_owned();
        let base = Url::parse(&page_url).map_err(|error| format!("invalid page URL: {error}"))?;
        let joined = base
            .join(&reference)
            .map_err(|error| format!("invalid URL {reference:?}: {error}"))?;
        if !matches!(joined.scheme(), "http" | "https") {
            return Err(format!("unsupported URL scheme: {}", joined.scheme()));
        }
        Ok(joined.to_string())
    });
    match resolved {
        Ok(url) => {
            let value = v8::String::new(scope, &url).expect("resolved url");
            rv.set(value.into());
        }
        Err(message) => throw_error(scope, &message),
    }
}

pub(super) fn resolve_import(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let specifier = string_arg(scope, &args, 0);
    let referrer = string_arg(scope, &args, 1);
    let resolved = with_host(|host| host.resolve_module(&specifier, &referrer));
    match resolved {
        Ok(url) => {
            let value = v8::String::new(scope, &url).expect("resolved module url");
            rv.set(value.into());
        }
        Err(message) => throw_error(scope, &message),
    }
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

fn set_bool(scope: &v8::PinScope, object: v8::Local<v8::Object>, name: &str, value: bool) {
    let key = v8::String::new(scope, name).expect("property key");
    let boolean = v8::Boolean::new(scope, value);
    let _ = object.create_data_property(scope, key.into(), boolean.into());
}

fn set_string(scope: &v8::PinScope, object: v8::Local<v8::Object>, name: &str, value: &str) {
    let key = v8::String::new(scope, name).expect("property key");
    let text = v8::String::new(scope, value).expect("property value");
    let _ = object.create_data_property(scope, key.into(), text.into());
}
