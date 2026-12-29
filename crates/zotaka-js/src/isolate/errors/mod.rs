mod rejection;

pub(crate) use rejection::promise_reject_callback;

use zotaka_protocol::{PageError, PageErrorKind};

#[derive(Default)]
pub struct TagOverrides {
    pub kind: Option<PageErrorKind>,
    pub message: Option<String>,
    pub source: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

pub(super) fn read_string_property(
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
        overrides.kind = PageErrorKind::from_name(&kind);
    }
    overrides.message = read_string_property(scope, value, "__zotakaMessage");
    overrides.source = read_string_property(scope, value, "__zotakaSource");
    overrides.line = read_u32_property(scope, value, "__zotakaLine");
    overrides.column = read_u32_property(scope, value, "__zotakaColumn");
    overrides
}

pub(crate) fn set_string_property(
    scope: &v8::PinScope<'_, '_>,
    object: v8::Local<v8::Object>,
    name: &str,
    value: &str,
) {
    let key = v8::String::new(scope, name).expect("property key");
    let text = v8::String::new(scope, value).expect("property value");
    let _ = object.create_data_property(scope, key.into(), text.into());
}

pub(crate) fn set_number_property(
    scope: &v8::PinScope<'_, '_>,
    object: v8::Local<v8::Object>,
    name: &str,
    value: f64,
) {
    let key = v8::String::new(scope, name).expect("property key");
    let number = v8::Number::new(scope, value);
    let _ = object.create_data_property(scope, key.into(), number.into());
}

pub(crate) fn set_bool_property(
    scope: &v8::PinScope<'_, '_>,
    object: v8::Local<v8::Object>,
    name: &str,
    value: bool,
) {
    let key = v8::String::new(scope, name).expect("property key");
    let boolean = v8::Boolean::new(scope, value);
    let _ = object.create_data_property(scope, key.into(), boolean.into());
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
        set_string_property(scope, object, "__zotakaKind", error.kind.as_name());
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
