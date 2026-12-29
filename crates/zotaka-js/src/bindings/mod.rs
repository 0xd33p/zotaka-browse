use v8::{FunctionCallbackArguments, Value};

use zotaka_core::dom::NodeId;

mod attrs;
mod errors;
mod fetch;
mod geometry;
mod nodes;
mod query;
mod session;
mod urls;

macro_rules! register {
    ($scope:expr, $native:expr, $name:literal, $func:expr) => {{
        let key = v8::String::new($scope, $name).expect("native key");
        let function = v8::Function::new($scope, $func).expect("native function");
        $native
            .set($scope, key.into(), function.into())
            .expect("native property");
    }};
}

pub fn install<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    global: v8::Local<'s, v8::Object>,
) -> v8::Local<'s, v8::Object> {
    let native = v8::Object::new(scope);
    register!(scope, native, "document_handle", nodes::document_handle);
    register!(scope, native, "title_get", nodes::title_get);
    register!(scope, native, "title_set", nodes::title_set);
    register!(scope, native, "body_handle", nodes::body_handle);
    register!(scope, native, "create_element", nodes::create_element);
    register!(scope, native, "create_text", nodes::create_text);
    register!(scope, native, "create_comment", nodes::create_comment);
    register!(scope, native, "node_type", nodes::node_type);
    register!(scope, native, "tag_name", nodes::tag_name);
    register!(scope, native, "inner_html", attrs::inner_html);
    register!(scope, native, "set_inner_html", attrs::set_inner_html);
    register!(scope, native, "text_content", attrs::text_content);
    register!(scope, native, "set_text_content", attrs::set_text_content);
    register!(scope, native, "append_child", nodes::append_child);
    register!(scope, native, "remove_child", nodes::remove_child);
    register!(scope, native, "parent_handle", nodes::parent_handle);
    register!(scope, native, "child_handles", nodes::child_handles);
    register!(scope, native, "has_attribute", attrs::has_attribute);
    register!(scope, native, "get_attribute", attrs::get_attribute);
    register!(scope, native, "set_attribute", attrs::set_attribute);
    register!(scope, native, "remove_attribute", attrs::remove_attribute);
    register!(scope, native, "get_element_by_id", attrs::get_element_by_id);
    register!(scope, native, "query_selector", query::query_selector);
    register!(
        scope,
        native,
        "query_selector_all",
        query::query_selector_all
    );
    register!(scope, native, "console", query::console);
    register!(scope, native, "layout_box", geometry::layout_box);
    register!(scope, native, "computed_style", geometry::computed_style);
    register!(scope, native, "viewport_size", geometry::viewport_size);
    register!(
        scope,
        native,
        "report_callback_error",
        errors::callback_error
    );
    register!(scope, native, "fetch_request", fetch::fetch_request);
    register!(scope, native, "resolve_url", urls::resolve_url);
    register!(scope, native, "resolve_import", urls::resolve_import);
    register!(scope, native, "cookie_get", session::cookie_get);
    register!(scope, native, "cookie_set", session::cookie_set);
    register!(scope, native, "storage_entries", session::storage_entries);
    register!(scope, native, "storage_get", session::storage_get);
    register!(scope, native, "storage_set", session::storage_set);
    register!(scope, native, "storage_remove", session::storage_remove);
    register!(scope, native, "storage_clear", session::storage_clear);
    register!(scope, native, "history_state", session::history_state);
    register!(scope, native, "history_length", session::history_length);
    register!(scope, native, "history_push", session::history_push);
    register!(scope, native, "history_replace", session::history_replace);
    register!(scope, native, "history_go", session::history_go);
    register!(scope, native, "location_info", session::location_info);
    register!(scope, native, "location_reload", session::location_reload);
    let attach_key = v8::String::new(scope, "__zotakaAttach").expect("attach key");
    if let Some(value) = global.get(scope, attach_key.into())
        && let Ok(attach) = v8::Local::<v8::Function>::try_from(value)
    {
        let global_value: v8::Local<Value> = global.into();
        attach.call(scope, global_value, &[native.into()]);
    }
    native
}

fn handle_arg(
    scope: &v8::PinScope,
    args: &FunctionCallbackArguments,
    index: i32,
) -> Option<NodeId> {
    let raw = args.get(index).int32_value(scope)?;
    (raw >= 0).then_some(NodeId(raw as usize))
}

fn string_arg(scope: &v8::PinScope, args: &FunctionCallbackArguments, index: i32) -> String {
    args.get(index).to_rust_string_lossy(scope)
}

pub(super) fn throw_error(scope: &mut v8::PinScope, message: &str) {
    let text = v8::String::new(scope, message).expect("error message");
    let exception = v8::Exception::error(scope, text);
    scope.throw_exception(exception);
}

pub(super) fn throw_named(scope: &mut v8::PinScope, name: &str, message: &str) {
    let text = v8::String::new(scope, message).expect("error message");
    let exception = v8::Exception::error(scope, text);
    if let Ok(object) = v8::Local::<v8::Object>::try_from(exception) {
        let key = v8::String::new(scope, "name").expect("error name key");
        let value = v8::String::new(scope, name).expect("error name");
        let _ = object.set(scope, key.into(), value.into());
    }
    scope.throw_exception(exception);
}
