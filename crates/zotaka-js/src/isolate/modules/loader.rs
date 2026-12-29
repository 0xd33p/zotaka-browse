use zotaka_protocol::{PageError, PageErrorKind};

use super::super::errors::{capture_error, throw_tagged};
use crate::engine::{MAX_MODULES, MAX_SCRIPT_BYTES};
use crate::host::Host;

pub(super) enum ModuleFailure {
    Error(PageError),
    Terminated,
}

pub(super) fn module_hash(module: v8::Local<v8::Module>) -> i32 {
    module.get_identity_hash().get()
}

pub(super) fn compile_and_register<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    host: &Host,
    module_url: &str,
    meta_url: &str,
    source: &str,
) -> Result<v8::Local<'s, v8::Module>, ModuleFailure> {
    if host.loader.borrow().module_count >= MAX_MODULES {
        return Err(ModuleFailure::Error(
            PageError::new(
                PageErrorKind::Network,
                format!("module limit exceeded: {MAX_MODULES} per navigation"),
            )
            .at(Some(module_url.to_owned()), None, None),
        ));
    }
    let compiled = {
        v8::tc_scope!(let tc, scope);
        let source_string = v8::String::new(tc, source).expect("module source");
        let origin_value: v8::Local<v8::Value> = v8::String::new(tc, module_url)
            .expect("module origin")
            .into();
        let origin = v8::ScriptOrigin::new(
            tc,
            origin_value,
            0,
            0,
            false,
            -1,
            None,
            false,
            false,
            true,
            None,
        );
        let mut compiler_source = v8::script_compiler::Source::new(source_string, Some(&origin));
        match v8::script_compiler::compile_module(tc, &mut compiler_source) {
            Some(module) => Ok(module),
            None => {
                if tc.has_terminated() {
                    Err(ModuleFailure::Terminated)
                } else if tc.has_caught() {
                    Err(ModuleFailure::Error(capture_error!(tc, module_url, false)))
                } else {
                    Err(ModuleFailure::Error(PageError::new(
                        PageErrorKind::SyntaxError,
                        "module compilation failed",
                    )))
                }
            }
        }
    };
    let module = compiled?;
    let global = v8::Global::new(scope, module);
    {
        let mut loader = host.loader.borrow_mut();
        loader.module_count += 1;
        loader
            .module_hashes
            .insert(module_hash(module), module_url.to_owned());
        loader
            .module_meta
            .insert(module_url.to_owned(), meta_url.to_owned());
        loader.modules.insert(module_url.to_owned(), global);
    }
    Ok(module)
}

pub(super) fn load_dependency<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    host: &Host,
    module_url: &str,
) -> Result<v8::Local<'s, v8::Module>, ModuleFailure> {
    let cached = {
        let loader = host.loader.borrow();
        loader
            .modules
            .get(module_url)
            .map(|global| v8::Local::new(scope, global))
    };
    if let Some(module) = cached {
        return Ok(module);
    }
    if host.loader.borrow().module_count >= MAX_MODULES {
        return Err(ModuleFailure::Error(
            PageError::new(
                PageErrorKind::Network,
                format!("module limit exceeded: {MAX_MODULES} per navigation"),
            )
            .at(Some(module_url.to_owned()), None, None),
        ));
    }
    let resource = host.fetch_resource(module_url, &[]).map_err(|message| {
        ModuleFailure::Error(
            PageError::new(
                PageErrorKind::Network,
                format!("failed to fetch module {module_url}: {message}"),
            )
            .at(Some(module_url.to_owned()), None, None),
        )
    })?;
    if resource.status != 0 && !(200..300).contains(&resource.status) {
        return Err(ModuleFailure::Error(
            PageError::new(
                PageErrorKind::Network,
                format!(
                    "failed to fetch module {module_url}: http status {}",
                    resource.status
                ),
            )
            .at(Some(module_url.to_owned()), None, None),
        ));
    }
    if resource.body.len() > MAX_SCRIPT_BYTES {
        return Err(ModuleFailure::Error(
            PageError::new(
                PageErrorKind::Network,
                format!("module exceeds {MAX_SCRIPT_BYTES} bytes: {module_url}"),
            )
            .at(Some(module_url.to_owned()), None, None),
        ));
    }
    let source = String::from_utf8_lossy(&resource.body);
    compile_and_register(scope, host, module_url, module_url, &source)
}

fn module_request_location(
    scope: &v8::PinScope<'_, '_>,
    referrer: v8::Local<v8::Module>,
    specifier: &str,
) -> (Option<u32>, Option<u32>) {
    let requests = referrer.get_module_requests();
    for index in 0..requests.length() {
        let Some(item) = requests.get(scope, index) else {
            continue;
        };
        let Ok(request) = v8::Local::<v8::ModuleRequest>::try_from(item) else {
            continue;
        };
        if request.get_specifier().to_rust_string_lossy(scope) != specifier {
            continue;
        }
        let location = referrer.source_offset_to_location(request.get_source_offset());
        let line = u32::try_from(location.get_line_number())
            .ok()
            .map(|value| value + 1);
        let column = u32::try_from(location.get_column_number())
            .ok()
            .map(|value| value + 1);
        return (line, column);
    }
    (None, None)
}

pub(super) fn resolve_module_callback<'s>(
    context: v8::Local<'s, v8::Context>,
    specifier: v8::Local<'s, v8::String>,
    _import_attributes: v8::Local<'s, v8::FixedArray>,
    referrer: v8::Local<'s, v8::Module>,
) -> Option<v8::Local<'s, v8::Module>> {
    v8::callback_scope!(unsafe scope, context);
    let specifier_text = specifier.to_rust_string_lossy(scope);
    let referrer_hash = module_hash(referrer);
    let referrer_url = crate::host::try_with_host(|host| {
        let loader = host.loader.borrow();
        loader
            .module_hashes
            .get(&referrer_hash)
            .cloned()
            .or_else(|| Some(host.page.borrow().url().to_owned()))
    })
    .flatten()?;
    let resolved = match crate::host::try_with_host(|host| {
        host.resolve_module(&specifier_text, &referrer_url)
    }) {
        Some(Ok(resolved)) => resolved,
        Some(Err(message)) => {
            let (line, column) = module_request_location(scope, referrer, &specifier_text);
            let error = PageError::new(PageErrorKind::Unsupported, message).at(
                Some(referrer_url),
                line,
                column,
            );
            throw_tagged(scope, &error);
            return None;
        }
        None => return None,
    };
    let loaded = crate::host::try_with_host(|host| load_dependency(scope, host, &resolved));
    match loaded {
        Some(Ok(module)) => Some(module),
        Some(Err(ModuleFailure::Error(error))) => {
            throw_tagged(scope, &error);
            None
        }
        Some(Err(ModuleFailure::Terminated)) | None => None,
    }
}
