use v8::PromiseRejectEvent;

use zotaka_protocol::{PageError, PageErrorKind};

use super::{read_string_property, tag_overrides};
use crate::host::try_with_host;

fn classify_rejection(scope: &v8::PinScope<'_, '_>, value: v8::Local<v8::Value>) -> PageError {
    let overrides = tag_overrides(scope, value);
    let kind = overrides.kind.unwrap_or(PageErrorKind::Exception);
    let message = overrides
        .message
        .or_else(|| read_string_property(scope, value, "message"))
        .unwrap_or_else(|| value.to_rust_string_lossy(scope));
    let mut source = overrides.source;
    let mut line = overrides.line;
    let mut column = overrides.column;
    if source.is_none()
        && let Some(stack) = read_string_property(scope, value, "stack")
    {
        let (stack_source, stack_line, stack_column) = parse_stack_location(&stack);
        source = stack_source;
        line = line.or(stack_line);
        column = column.or(stack_column);
    }
    PageError::new(kind, message).at(source, line, column)
}

fn parse_stack_location(stack: &str) -> (Option<String>, Option<u32>, Option<u32>) {
    for line in stack.lines().skip(1) {
        let start = line.find("http://").or_else(|| line.find("https://"));
        let Some(start) = start else {
            continue;
        };
        let rest = &line[start..];
        let end = rest.find([')', ' ', '\t']).unwrap_or(rest.len());
        let candidate = &rest[..end];
        let parts: Vec<&str> = candidate.rsplitn(3, ':').collect();
        if parts.len() == 3
            && let (Ok(column), Ok(line_number)) =
                (parts[0].parse::<u32>(), parts[1].parse::<u32>())
        {
            return (Some(parts[2].to_owned()), Some(line_number), Some(column));
        }
        return (Some(candidate.to_owned()), None, None);
    }
    (None, None, None)
}

pub(crate) unsafe extern "C" fn promise_reject_callback(message: v8::PromiseRejectMessage) {
    match message.get_event() {
        PromiseRejectEvent::PromiseRejectWithNoHandler => {
            let hash = message.get_promise().get_identity_hash().get();
            v8::callback_scope!(unsafe scope, &message);
            v8::scope!(let scope, scope);
            let error = message
                .get_value()
                .map(|value| classify_rejection(scope, value))
                .unwrap_or_else(|| {
                    PageError::new(
                        PageErrorKind::Exception,
                        "unhandled promise rejection without a value",
                    )
                });
            let _ = try_with_host(|host| host.record_pending_rejection(hash, error));
        }
        PromiseRejectEvent::PromiseHandlerAddedAfterReject => {
            let hash = message.get_promise().get_identity_hash().get();
            let _ = try_with_host(|host| host.remove_pending_rejection(hash));
        }
        _ => {}
    }
}
