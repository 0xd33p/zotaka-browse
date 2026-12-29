use v8::PromiseRejectEvent;

use zotaka_protocol::{PageError, PageErrorKind};

use crate::host::try_with_host;

#[derive(Default)]
pub struct TagOverrides {
    pub kind: Option<PageErrorKind>,
    pub message: Option<String>,
    pub source: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

pub fn kind_name(kind: PageErrorKind) -> &'static str {
    match kind {
        PageErrorKind::Exception => "exception",
        PageErrorKind::SyntaxError => "syntax_error",
        PageErrorKind::Timeout => "timeout",
        PageErrorKind::HeapLimit => "heap_limit",
        PageErrorKind::Network => "network",
        PageErrorKind::Unsupported => "unsupported",
    }
}

fn parse_kind(name: &str) -> Option<PageErrorKind> {
    match name {
        "exception" => Some(PageErrorKind::Exception),
        "syntax_error" => Some(PageErrorKind::SyntaxError),
        "timeout" => Some(PageErrorKind::Timeout),
        "heap_limit" => Some(PageErrorKind::HeapLimit),
        "network" => Some(PageErrorKind::Network),
        "unsupported" => Some(PageErrorKind::Unsupported),
        _ => None,
    }
}

fn read_string_property(
    scope: &v8::PinScope<'_, '_>,
    value: v8::Local<v8::Value>,
    name: &str,
) -> Option<String> {
    let object = v8::Local::<v8::Object>::try_from(value).ok()?;
    let key = v8::String::new(scope, name)?;
    let property = object.get(scope, key.into())?;
    if !property.is_string() {
        return None;
    }
    let text = property.to_rust_string_lossy(scope);
    (!text.is_empty()).then_some(text)
}

fn read_u32_property(
    scope: &v8::PinScope<'_, '_>,
    value: v8::Local<v8::Value>,
    name: &str,
) -> Option<u32> {
    let object = v8::Local::<v8::Object>::try_from(value).ok()?;
    let key = v8::String::new(scope, name)?;
    let property = object.get(scope, key.into())?;
    let number = property.number_value(scope)?;
    (number.is_finite() && number >= 0.0).then_some(number as u32)
}

pub fn tag_overrides(scope: &v8::PinScope<'_, '_>, value: v8::Local<v8::Value>) -> TagOverrides {
    let mut overrides = TagOverrides::default();
    if let Some(kind) = read_string_property(scope, value, "__zotakaKind") {
        overrides.kind = parse_kind(&kind);
    }
    overrides.message = read_string_property(scope, value, "__zotakaMessage");
    overrides.source = read_string_property(scope, value, "__zotakaSource");
    overrides.line = read_u32_property(scope, value, "__zotakaLine");
    overrides.column = read_u32_property(scope, value, "__zotakaColumn");
    if overrides.kind.is_none()
        && let Some(name) = read_string_property(scope, value, "name")
        && name == "SyntaxError"
    {
        overrides.kind = Some(PageErrorKind::SyntaxError);
    }
    overrides
}

fn set_string_property(
    scope: &v8::PinScope<'_, '_>,
    object: v8::Local<v8::Object>,
    name: &str,
    value: &str,
) {
    let key = v8::String::new(scope, name).expect("property key");
    let text = v8::String::new(scope, value).expect("property value");
    let _ = object.create_data_property(scope, key.into(), text.into());
}

fn set_number_property(
    scope: &v8::PinScope<'_, '_>,
    object: v8::Local<v8::Object>,
    name: &str,
    value: f64,
) {
    let key = v8::String::new(scope, name).expect("property key");
    let number = v8::Number::new(scope, value);
    let _ = object.create_data_property(scope, key.into(), number.into());
}

pub fn tagged_error<'s>(
    scope: &v8::PinScope<'s, '_>,
    error: &PageError,
) -> v8::Local<'s, v8::Value> {
    let message = v8::String::new(scope, &error.message).expect("error message");
    let exception = match error.kind {
        PageErrorKind::SyntaxError => v8::Exception::syntax_error(scope, message),
        _ => v8::Exception::error(scope, message),
    };
    if let Ok(object) = v8::Local::<v8::Object>::try_from(exception) {
        set_string_property(scope, object, "__zotakaKind", kind_name(error.kind));
        set_string_property(scope, object, "__zotakaMessage", &error.message);
        if let Some(source) = &error.source {
            set_string_property(scope, object, "__zotakaSource", source);
        }
        if let Some(line) = error.line {
            set_number_property(scope, object, "__zotakaLine", f64::from(line));
        }
        if let Some(column) = error.column {
            set_number_property(scope, object, "__zotakaColumn", f64::from(column));
        }
    }
    exception
}

pub fn throw_tagged(scope: &mut v8::PinScope<'_, '_>, error: &PageError) {
    let exception = tagged_error(scope, error);
    scope.throw_exception(exception);
}

pub fn classify_rejection(scope: &v8::PinScope<'_, '_>, value: v8::Local<v8::Value>) -> PageError {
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

pub unsafe extern "C" fn promise_reject_callback(message: v8::PromiseRejectMessage) {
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

macro_rules! capture_error {
    ($tc:expr, $origin:expr, $compiled_ok:expr) => {{
        let tc = $tc;
        let mut kind = if $compiled_ok {
            zotaka_protocol::PageErrorKind::Exception
        } else {
            zotaka_protocol::PageErrorKind::SyntaxError
        };
        let mut message = tc
            .message()
            .map(|message| message.get(tc).to_rust_string_lossy(tc))
            .filter(|text: &String| !text.is_empty())
            .or_else(|| {
                tc.exception()
                    .map(|exception| exception.to_rust_string_lossy(tc))
            })
            .unwrap_or_else(|| "script error".to_owned());
        let mut source = None;
        let mut line = None;
        let mut column = None;
        if let Some(captured) = tc.message() {
            if let Some(name) = captured.get_script_resource_name(tc) {
                let text = name.to_rust_string_lossy(tc);
                if !text.is_empty() {
                    source = Some(text);
                }
            }
            line = captured
                .get_line_number(tc)
                .and_then(|value| u32::try_from(value).ok());
            column = u32::try_from(captured.get_start_column()).ok();
        }
        if let Some(exception) = tc.exception() {
            let overrides = crate::isolate::errors::tag_overrides(tc, exception);
            if let Some(tagged_kind) = overrides.kind {
                kind = tagged_kind;
            }
            if let Some(tagged_message) = overrides.message {
                message = tagged_message;
            }
            if let Some(tagged_source) = overrides.source {
                source = Some(tagged_source);
            }
            if overrides.line.is_some() {
                line = overrides.line;
            }
            if overrides.column.is_some() {
                column = overrides.column;
            }
        }
        if source.is_none() && !$origin.is_empty() {
            source = Some($origin.to_owned());
        }
        zotaka_protocol::PageError::new(kind, message).at(source, line, column)
    }};
}

pub(crate) use capture_error;
