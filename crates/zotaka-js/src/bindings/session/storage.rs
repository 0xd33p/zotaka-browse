use v8::{FunctionCallbackArguments, ReturnValue, Value};

use super::{kind_arg, page_url, session_call};
use crate::bindings::{string_arg, throw_error, throw_named};
use zotaka_protocol::{SessionOp, SessionReply};

pub(crate) fn storage_entries(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let kind = kind_arg(scope, &args);
    let url = page_url();
    match session_call(SessionOp::StorageList { kind, url }) {
        SessionReply::Entries(entries) => {
            let array = v8::Array::new(scope, entries.len() as i32);
            for (index, (key, value)) in entries.iter().enumerate() {
                let pair = v8::Array::new(scope, 2);
                let key_value = v8::String::new(scope, key).expect("storage key");
                let value_value = v8::String::new(scope, value).expect("storage value");
                pair.set_index(scope, 0, key_value.into());
                pair.set_index(scope, 1, value_value.into());
                array.set_index(scope, index as u32, pair.into());
            }
            rv.set(array.into());
        }
        SessionReply::Error(message) => throw_error(scope, &message),
        _ => throw_error(scope, "unexpected session reply"),
    }
}

pub(crate) fn storage_get(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let kind = kind_arg(scope, &args);
    let key = string_arg(scope, &args, 1);
    let url = page_url();
    match session_call(SessionOp::StorageGet { kind, url, key }) {
        SessionReply::Text(Some(value)) => {
            let value = v8::String::new(scope, &value).expect("storage value");
            rv.set(value.into());
        }
        SessionReply::Text(None) => {
            let null = v8::null(scope);
            rv.set(null.into());
        }
        SessionReply::Error(message) => throw_error(scope, &message),
        _ => throw_error(scope, "unexpected session reply"),
    }
}

pub(crate) fn storage_set(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    _rv: ReturnValue<Value>,
) {
    let kind = kind_arg(scope, &args);
    let key = string_arg(scope, &args, 1);
    let value = string_arg(scope, &args, 2);
    let url = page_url();
    match session_call(SessionOp::StorageSet {
        kind,
        url,
        key,
        value,
    }) {
        SessionReply::Ok => {}
        SessionReply::Error(message) => {
            if message.contains("quota") {
                throw_named(scope, "QuotaExceededError", &message);
            } else {
                throw_error(scope, &message);
            }
        }
        _ => throw_error(scope, "unexpected session reply"),
    }
}

pub(crate) fn storage_remove(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    _rv: ReturnValue<Value>,
) {
    let kind = kind_arg(scope, &args);
    let key = string_arg(scope, &args, 1);
    let url = page_url();
    if let SessionReply::Error(message) = session_call(SessionOp::StorageRemove { kind, url, key })
    {
        throw_error(scope, &message);
    }
}

pub(crate) fn storage_clear(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    _rv: ReturnValue<Value>,
) {
    let kind = kind_arg(scope, &args);
    let url = page_url();
    if let SessionReply::Error(message) = session_call(SessionOp::StorageClear { kind, url }) {
        throw_error(scope, &message);
    }
}
