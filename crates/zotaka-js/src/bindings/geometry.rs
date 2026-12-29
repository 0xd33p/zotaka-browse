use v8::{FunctionCallbackArguments, ReturnValue, Value};

use super::{handle_arg, string_arg};
use crate::host::with_host;
use zotaka_core::{VIEWPORT_HEIGHT, VIEWPORT_WIDTH};
use zotaka_protocol::{PageError, PageErrorKind};

pub(super) fn layout_box(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let rect = with_host(|host| {
        let Some(id) = handle_arg(scope, &args, 0) else {
            return None;
        };
        let mut page = host.page.borrow_mut();
        if !page.dom().has_node(id) {
            return None;
        }
        page.layout_box(id)
    });
    let Some(rect) = rect else {
        rv.set(v8::null(scope).into());
        return;
    };
    let object = v8::Object::new(scope);
    for (key, value) in [
        ("x", rect.x),
        ("y", rect.y),
        ("width", rect.width),
        ("height", rect.height),
    ] {
        let key = v8::String::new(scope, key).expect("rect key");
        let value = v8::Number::new(scope, f64::from(value));
        object
            .set(scope, key.into(), value.into())
            .expect("rect property");
    }
    rv.set(object.into());
}

pub(super) fn computed_style(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let properties = with_host(|host| {
        let Some(id) = handle_arg(scope, &args, 0) else {
            return Vec::new();
        };
        let mut page = host.page.borrow_mut();
        if !page.dom().has_node(id) {
            return Vec::new();
        }
        page.computed_style_properties(id).unwrap_or_default()
    });
    let object = v8::Object::new(scope);
    for (name, value) in properties {
        let key = v8::String::new(scope, &name).expect("style key");
        let value = v8::String::new(scope, &value).expect("style value");
        object
            .set(scope, key.into(), value.into())
            .expect("style property");
    }
    rv.set(object.into());
}

pub(super) fn viewport_size(
    scope: &mut v8::PinScope,
    _args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let array = v8::Array::new(scope, 2);
    let width = v8::Number::new(scope, f64::from(VIEWPORT_WIDTH));
    let height = v8::Number::new(scope, f64::from(VIEWPORT_HEIGHT));
    array.set_index(scope, 0, width.into());
    array.set_index(scope, 1, height.into());
    rv.set(array.into());
}

pub(super) fn callback_error(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    _rv: ReturnValue<Value>,
) {
    let message = string_arg(scope, &args, 0);
    with_host(|host| host.record_error(PageError::new(PageErrorKind::Exception, message)));
}
