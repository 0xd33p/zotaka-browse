use url::Url;
use v8::{FunctionCallbackArguments, ReturnValue, Value};

use super::{page_url, session_call};
use crate::bindings::{string_arg, throw_error, throw_named};
use crate::host::with_host;
use crate::isolate::errors::{set_bool_property, set_string_property};
use zotaka_protocol::{SessionOp, SessionReply};

pub(crate) fn history_state(
    scope: &mut v8::PinScope,
    _args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let text = match session_call(SessionOp::HistoryState) {
        SessionReply::Text(Some(text)) => text,
        SessionReply::Text(None) => "null".to_owned(),
        SessionReply::Error(message) => {
            throw_error(scope, &message);
            return;
        }
        _ => "null".to_owned(),
    };
    let value = v8::String::new(scope, &text).expect("history state");
    rv.set(value.into());
}

pub(crate) fn history_length(
    scope: &mut v8::PinScope,
    _args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    match session_call(SessionOp::HistoryLength) {
        SessionReply::Count(count) => {
            let value = v8::Number::new(scope, count as f64);
            rv.set(value.into());
        }
        SessionReply::Error(message) => throw_error(scope, &message),
        _ => throw_error(scope, "unexpected session reply"),
    }
}

pub(crate) fn history_push(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    rv: ReturnValue<Value>,
) {
    history_update(scope, args, rv, true);
}

pub(crate) fn history_replace(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    rv: ReturnValue<Value>,
) {
    history_update(scope, args, rv, false);
}

fn history_update(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
    push: bool,
) {
    let state_json = string_arg(scope, &args, 0);
    let url_value = args.get(1);
    let url_arg = if url_value.is_null() || url_value.is_undefined() {
        None
    } else {
        Some(url_value.to_rust_string_lossy(scope))
    };
    let current = page_url();
    let Ok(base) = Url::parse(&current) else {
        throw_error(scope, "invalid document URL");
        return;
    };
    let target = match url_arg {
        Some(reference) => match base.join(&reference) {
            Ok(target) => target,
            Err(error) => {
                throw_error(scope, &format!("invalid history URL: {error}"));
                return;
            }
        },
        None => base.clone(),
    };
    if !matches!(target.scheme(), "http" | "https") {
        throw_error(scope, "unsupported history URL scheme");
        return;
    }
    let same_origin = target.scheme() == base.scheme()
        && target.host_str() == base.host_str()
        && target.port_or_known_default() == base.port_or_known_default();
    if !same_origin {
        throw_named(
            scope,
            "SecurityError",
            &format!("history URL is cross-origin: {target}"),
        );
        return;
    }
    let url = target.to_string();
    let op = if push {
        SessionOp::HistoryPush {
            url: url.clone(),
            state: state_json,
        }
    } else {
        SessionOp::HistoryReplace {
            url: url.clone(),
            state: state_json,
        }
    };
    match session_call(op) {
        SessionReply::Ok => {
            with_host(|host| host.page.borrow_mut().set_url(&url));
            let null = v8::null(scope);
            rv.set(null.into());
        }
        SessionReply::Error(message) => throw_error(scope, &message),
        _ => throw_error(scope, "unexpected session reply"),
    }
}

pub(crate) fn history_go(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let raw = args.get(0).number_value(scope).unwrap_or(0.0);
    let delta = if raw.is_finite() {
        raw.trunc().clamp(-1_000_000.0, 1_000_000.0) as i64
    } else {
        0
    };
    let object = v8::Object::new(scope);
    if delta == 0 {
        with_host(|host| host.request_reload());
        set_bool_property(scope, object, "moved", false);
        set_string_property(scope, object, "state", "null");
        rv.set(object.into());
        return;
    }
    match session_call(SessionOp::HistoryGo { delta }) {
        SessionReply::HistoryMove { moved, url, state } => {
            if moved {
                with_host(|host| host.page.borrow_mut().set_url(&url));
            }
            set_bool_property(scope, object, "moved", moved);
            set_string_property(scope, object, "state", &state);
            rv.set(object.into());
        }
        SessionReply::Error(message) => throw_error(scope, &message),
        _ => throw_error(scope, "unexpected session reply"),
    }
}
