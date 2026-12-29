use v8::{FunctionCallbackArguments, ReturnValue, Value};

use super::string_arg;
use crate::host::with_host;
use zotaka_protocol::{PageError, PageErrorKind};

pub(super) fn callback_error(
    scope: &mut v8::PinScope,
    args: FunctionCallbackArguments,
    _rv: ReturnValue<Value>,
) {
    let message = string_arg(scope, &args, 0);
    with_host(|host| host.record_error(PageError::new(PageErrorKind::Exception, message)));
}
