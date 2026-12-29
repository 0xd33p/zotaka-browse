use v8::{FunctionCallbackArguments, ReturnValue, Value};

use super::{handle_arg, string_arg, throw_error};
use crate::host::with_host;
use zotaka_protocol::ConsoleLevel;

pub(super) fn query_selector(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let Some(root) = handle_arg(scope, &args, 0) else {
        rv.set_int32(-1);
        return;
    };
    let selector = string_arg(scope, &args, 1);
    let result = with_host(|host| {
        let page = host.page.borrow();
        if !page.dom().has_node(root) {
            return Ok(None);
        }
        page.dom().query_selector(root, &selector)
    });
    match result {
        Ok(found) => rv.set_int32(found.map_or(-1, |id| id.0 as i32)),
        Err(message) => throw_error(scope, &message),
    }
}

pub(super) fn query_selector_all(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let Some(root) = handle_arg(scope, &args, 0) else {
        let array = v8::Array::new(scope, 0);
        rv.set(array.into());
        return;
    };
    let selector = string_arg(scope, &args, 1);
    let result = with_host(|host| {
        let page = host.page.borrow();
        if !page.dom().has_node(root) {
            return Ok(Vec::new());
        }
        page.dom().query_selector_all(root, &selector)
    });
    match result {
        Ok(found) => {
            let array = v8::Array::new(scope, found.len() as i32);
            for (index, id) in found.iter().enumerate() {
                let value = v8::Integer::new(scope, id.0 as i32);
                array.set_index(scope, index as u32, value.into());
            }
            rv.set(array.into());
        }
        Err(message) => throw_error(scope, &message),
    }
}

pub(super) fn console(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    _rv: ReturnValue<Value>,
) {
    let level = match args.get(0).int32_value(scope).unwrap_or(0) {
        1 => ConsoleLevel::Info,
        2 => ConsoleLevel::Warn,
        3 => ConsoleLevel::Error,
        4 => ConsoleLevel::Debug,
        _ => ConsoleLevel::Log,
    };
    let message = string_arg(scope, &args, 1);
    with_host(|host| host.record_console(level, message));
}
