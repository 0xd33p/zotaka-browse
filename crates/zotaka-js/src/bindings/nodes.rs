use v8::{FunctionCallbackArguments, ReturnValue, Value};

use super::{handle_arg, string_arg};
use crate::host::with_host;

pub(super) fn document_handle(
    _scope: &mut v8::PinScope,
    _args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    rv.set_int32(with_host(|host| {
        host.page.borrow().dom().document().0 as i32
    }));
}

pub(super) fn title_get(
    scope: &mut v8::PinScope,
    _args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let title = with_host(|host| host.page.borrow().title());
    let value = v8::String::new(scope, &title).expect("string");
    rv.set(value.into());
}

pub(super) fn title_set(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    _rv: ReturnValue<Value>,
) {
    let title = string_arg(scope, &args, 0);
    with_host(|host| host.page.borrow_mut().dom_mut().set_document_title(&title));
}

pub(super) fn body_handle(
    _scope: &mut v8::PinScope,
    _args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let handle = with_host(|host| {
        host.page
            .borrow()
            .dom()
            .find_element("body")
            .map_or(-1, |id| id.0 as i32)
    });
    rv.set_int32(handle);
}

pub(super) fn create_element(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let tag = string_arg(scope, &args, 0);
    let handle = with_host(|host| {
        host.page
            .borrow_mut()
            .dom_mut()
            .create_element(&tag)
            .map_or(-1, |id| id.0 as i32)
    });
    rv.set_int32(handle);
}

pub(super) fn create_text(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let text = string_arg(scope, &args, 0);
    let handle = with_host(|host| host.page.borrow_mut().dom_mut().create_text(&text).0 as i32);
    rv.set_int32(handle);
}

pub(super) fn create_comment(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let text = string_arg(scope, &args, 0);
    let handle = with_host(|host| host.page.borrow_mut().dom_mut().create_comment(&text).0 as i32);
    rv.set_int32(handle);
}

pub(super) fn node_type(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let node_type = with_host(|host| {
        let Some(id) = handle_arg(scope, &args, 0) else {
            return -1;
        };
        let page = host.page.borrow();
        if !page.dom().has_node(id) {
            return -1;
        }
        page.dom().node_type(id) as i32
    });
    rv.set_int32(node_type);
}

pub(super) fn tag_name(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let name = with_host(|host| {
        let Some(id) = handle_arg(scope, &args, 0) else {
            return String::new();
        };
        let page = host.page.borrow();
        if !page.dom().has_node(id) {
            return String::new();
        }
        match page.dom().node_type(id) {
            1 => page.dom().local_name(id).unwrap_or_default(),
            3 => "#text".to_owned(),
            8 => "#comment".to_owned(),
            9 => "#document".to_owned(),
            _ => "#node".to_owned(),
        }
    });
    let value = v8::String::new(scope, &name).expect("string");
    rv.set(value.into());
}

pub(super) fn append_child(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let appended = with_host(|host| {
        let (Some(parent), Some(child)) =
            (handle_arg(scope, &args, 0), handle_arg(scope, &args, 1))
        else {
            return false;
        };
        let mut page = host.page.borrow_mut();
        if !page.dom().has_node(parent) || !page.dom().has_node(child) {
            return false;
        }
        page.dom_mut().append_child(parent, child)
    });
    rv.set_bool(appended);
}

pub(super) fn remove_child(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let removed = with_host(|host| {
        let (Some(parent), Some(child)) =
            (handle_arg(scope, &args, 0), handle_arg(scope, &args, 1))
        else {
            return false;
        };
        let mut page = host.page.borrow_mut();
        if !page.dom().has_node(parent) || !page.dom().has_node(child) {
            return false;
        }
        page.dom_mut().remove_child(parent, child)
    });
    rv.set_bool(removed);
}

pub(super) fn parent_handle(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let handle = with_host(|host| {
        let Some(id) = handle_arg(scope, &args, 0) else {
            return -1;
        };
        let page = host.page.borrow();
        if !page.dom().has_node(id) {
            return -1;
        }
        page.dom().parent(id).map_or(-1, |parent| parent.0 as i32)
    });
    rv.set_int32(handle);
}

pub(super) fn child_handles(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let handles = with_host(|host| {
        let Some(id) = handle_arg(scope, &args, 0) else {
            return Vec::new();
        };
        let page = host.page.borrow();
        if !page.dom().has_node(id) {
            return Vec::new();
        }
        page.dom()
            .children(id)
            .into_iter()
            .map(|child| child.0 as i32)
            .collect()
    });
    let array = v8::Array::new(scope, handles.len() as i32);
    for (index, handle) in handles.iter().enumerate() {
        let value = v8::Integer::new(scope, *handle);
        array.set_index(scope, index as u32, value.into());
    }
    rv.set(array.into());
}
