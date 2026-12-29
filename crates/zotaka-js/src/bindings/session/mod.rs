use url::Url;
use v8::{FunctionCallbackArguments, ReturnValue, Value};

use super::{string_arg, throw_error};
use crate::host::with_host;
use crate::isolate::errors::set_string_property;
use zotaka_protocol::{SessionOp, SessionReply, StorageKind};

mod history;
mod storage;

pub(crate) use history::{
    history_go, history_length, history_push, history_replace, history_state,
};
pub(crate) use storage::{
    storage_clear, storage_entries, storage_get, storage_remove, storage_set,
};

fn page_url() -> String {
    with_host(|host| host.page.borrow().url().to_owned())
}

fn session_call(op: SessionOp) -> SessionReply {
    with_host(|host| host.session_call(op))
}

fn kind_arg(scope: &v8::PinScope, args: &FunctionCallbackArguments) -> StorageKind {
    match args.get(0).int32_value(scope) {
        Some(1) => StorageKind::Session,
        _ => StorageKind::Local,
    }
}

pub(super) fn cookie_get(
    scope: &mut v8::PinScope,
    _args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let url = page_url();
    let text = match session_call(SessionOp::Cookies { url }) {
        SessionReply::Text(Some(text)) => text,
        SessionReply::Text(None) => String::new(),
        SessionReply::Error(message) => {
            throw_error(scope, &message);
            return;
        }
        _ => String::new(),
    };
    let value = v8::String::new(scope, &text).expect("cookie text");
    rv.set(value.into());
}

pub(super) fn cookie_set(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    _rv: ReturnValue<Value>,
) {
    let cookie = string_arg(scope, &args, 0);
    let url = page_url();
    let _ = session_call(SessionOp::SetCookie { url, cookie });
}

pub(super) fn location_info(
    scope: &mut v8::PinScope,
    _args: FunctionCallbackArguments,
    mut rv: ReturnValue<Value>,
) {
    let current = page_url();
    let object = v8::Object::new(scope);
    if let Ok(parsed) = Url::parse(&current) {
        let hostname = parsed.host_str().unwrap_or("").to_owned();
        let port = parsed
            .port()
            .map(|port| port.to_string())
            .unwrap_or_default();
        let host = if port.is_empty() {
            hostname.clone()
        } else {
            format!("{hostname}:{port}")
        };
        let pathname = if parsed.path().is_empty() {
            "/".to_owned()
        } else {
            parsed.path().to_owned()
        };
        let search = parsed
            .query()
            .map(|query| format!("?{query}"))
            .unwrap_or_default();
        let hash = parsed
            .fragment()
            .map(|fragment| format!("#{fragment}"))
            .unwrap_or_default();
        let values = [
            ("href", parsed.as_str().to_owned()),
            ("origin", parsed.origin().ascii_serialization()),
            ("protocol", format!("{}:", parsed.scheme())),
            ("host", host),
            ("hostname", hostname),
            ("port", port),
            ("pathname", pathname),
            ("search", search),
            ("hash", hash),
        ];
        for (name, value) in values {
            set_string_property(scope, object, name, &value);
        }
    }
    rv.set(object.into());
}

pub(super) fn location_reload(
    _scope: &mut v8::PinScope,
    _args: FunctionCallbackArguments,
    _rv: ReturnValue<Value>,
) {
    with_host(|host| host.request_reload());
}
