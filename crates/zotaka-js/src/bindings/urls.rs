use url::Url;
use v8::{FunctionCallbackArguments, ReturnValue, Value};

use super::{string_arg, throw_error};
use crate::host::with_host;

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
