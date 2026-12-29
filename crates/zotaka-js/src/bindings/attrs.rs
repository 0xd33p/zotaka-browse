use v8::{FunctionCallbackArguments, ReturnValue, Value};

use super::{handle_arg, string_arg};
use crate::host::with_host;

pub(super) fn has_attribute(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let name = string_arg(scope, &args, 1);
    let present = with_host(|host| {
        let Some(id) = handle_arg(scope, &args, 0) else {
            return false;
        };
        let page = host.page.borrow();
        page.dom().has_node(id) && page.dom().has_attribute(id, &name)
    });
    rv.set_bool(present);
}

pub(super) fn get_attribute(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let name = string_arg(scope, &args, 1);
    let value = with_host(|host| {
        let Some(id) = handle_arg(scope, &args, 0) else {
            return String::new();
        };
        let page = host.page.borrow();
        if !page.dom().has_node(id) {
            return String::new();
        }
        page.dom().attribute(id, &name).unwrap_or_default()
    });
    let value = v8::String::new(scope, &value).expect("string");
    rv.set(value.into());
}

pub(super) fn set_attribute(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    _rv: ReturnValue<Value>,
) {
    let name = string_arg(scope, &args, 1);
    let value = string_arg(scope, &args, 2);
    with_host(|host| {
        if let Some(id) = handle_arg(scope, &args, 0) {
            let mut page = host.page.borrow_mut();
            if page.dom().has_node(id) {
                page.dom_mut().set_attribute(id, &name, &value);
            }
        }
    });
}

pub(super) fn remove_attribute(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    _rv: ReturnValue<Value>,
) {
    let name = string_arg(scope, &args, 1);
    with_host(|host| {
        if let Some(id) = handle_arg(scope, &args, 0) {
            let mut page = host.page.borrow_mut();
            if page.dom().has_node(id) {
                page.dom_mut().remove_attribute(id, &name);
            }
        }
    });
}

pub(super) fn get_element_by_id(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let value = string_arg(scope, &args, 0);
    let handle = with_host(|host| {
        host.page
            .borrow()
            .dom()
            .find_by_id(&value)
            .map_or(-1, |id| id.0 as i32)
    });
    rv.set_int32(handle);
}

pub(super) fn inner_html(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let html = with_host(|host| {
        let Some(id) = handle_arg(scope, &args, 0) else {
            return String::new();
        };
        let page = host.page.borrow();
        if !page.dom().has_node(id) {
            return String::new();
        }
        page.dom().inner_html(id)
    });
    let value = v8::String::new(scope, &html).expect("string");
    rv.set(value.into());
}

pub(super) fn set_inner_html(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    _rv: ReturnValue<Value>,
) {
    let html = string_arg(scope, &args, 1);
    with_host(|host| {
        if let Some(id) = handle_arg(scope, &args, 0) {
            let mut page = host.page.borrow_mut();
            if page.dom().has_node(id) {
                page.dom_mut().set_inner_html(id, &html);
            }
        }
    });
}

pub(super) fn text_content(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let text = with_host(|host| {
        let Some(id) = handle_arg(scope, &args, 0) else {
            return String::new();
        };
        let page = host.page.borrow();
        if !page.dom().has_node(id) {
            return String::new();
        }
        page.dom().text_content(id)
    });
    let value = v8::String::new(scope, &text).expect("string");
    rv.set(value.into());
}

pub(super) fn set_text_content(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    _rv: ReturnValue<Value>,
) {
    let text = string_arg(scope, &args, 1);
    with_host(|host| {
        if let Some(id) = handle_arg(scope, &args, 0) {
            let mut page = host.page.borrow_mut();
            if page.dom().has_node(id) {
                page.dom_mut().set_text_content(id, &text);
            }
        }
    });
}
