use v8::ModuleStatus;

use zotaka_protocol::{PageError, PageErrorKind};

use super::super::errors::{capture_error, tagged_error};
use super::super::exec::termination_signal;
use super::loader::{ModuleFailure, load_dependency, module_hash, resolve_module_callback};
use crate::host::Host;

enum DynamicOutcome<'s> {
    Promise(v8::Local<'s, v8::Promise>),
    Terminated,
}

fn rejected_promise<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    error: &PageError,
) -> Option<v8::Local<'s, v8::Promise>> {
    let resolver = v8::PromiseResolver::new(scope)?;
    let promise = resolver.get_promise(scope);
    let value = tagged_error(scope, error);
    resolver.reject(scope, value);
    Some(promise)
}

fn call_global_function<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    name: &str,
    args: &[v8::Local<'s, v8::Value>],
) -> Option<v8::Local<'s, v8::Value>> {
    let context = scope.get_current_context();
    let global = context.global(scope);
    let key = v8::String::new(scope, name)?;
    let function = v8::Local::<v8::Function>::try_from(global.get(scope, key.into())?).ok()?;
    function.call(scope, global.into(), args)
}

fn import_dynamic<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    host: &Host,
    referrer: &str,
    specifier: &str,
) -> Result<DynamicOutcome<'s>, PageError> {
    let resolved = host
        .resolve_module(specifier, referrer)
        .map_err(|message| {
            PageError::new(PageErrorKind::Unsupported, message).at(
                Some(referrer.to_owned()),
                None,
                None,
            )
        })?;
    let module = match load_dependency(scope, host, &resolved) {
        Ok(module) => module,
        Err(ModuleFailure::Error(error)) => return Err(error),
        Err(ModuleFailure::Terminated) => return Ok(DynamicOutcome::Terminated),
    };
    let status = module.get_status();
    if matches!(status, ModuleStatus::Uninstantiated) {
        let instantiated = {
            v8::tc_scope!(let tc, scope);
            let result = module.instantiate_module(tc, resolve_module_callback);
            if result == Some(true) {
                Ok(())
            } else if termination_signal(host, tc.has_terminated()).is_some() {
                Err(ModuleFailure::Terminated)
            } else if tc.has_caught() {
                Err(ModuleFailure::Error(capture_error!(tc, &resolved, true)))
            } else {
                Err(ModuleFailure::Error(PageError::new(
                    PageErrorKind::Exception,
                    "module instantiation failed",
                )))
            }
        };
        match instantiated {
            Ok(()) => {}
            Err(ModuleFailure::Error(error)) => return Err(error),
            Err(ModuleFailure::Terminated) => return Ok(DynamicOutcome::Terminated),
        }
    } else if matches!(status, ModuleStatus::Errored) {
        return Err(PageError::new(
            PageErrorKind::Exception,
            format!("module is in an errored state: {resolved}"),
        ));
    }
    let evaluation = {
        v8::tc_scope!(let tc, scope);
        match module.evaluate(tc) {
            Some(value) => Ok(value),
            None => {
                if termination_signal(host, tc.has_terminated()).is_some() {
                    Err(ModuleFailure::Terminated)
                } else if tc.has_caught() {
                    Err(ModuleFailure::Error(capture_error!(tc, &resolved, true)))
                } else {
                    Err(ModuleFailure::Error(PageError::new(
                        PageErrorKind::Exception,
                        "module evaluation failed",
                    )))
                }
            }
        }
    };
    let value = match evaluation {
        Ok(value) => value,
        Err(ModuleFailure::Error(error)) => return Err(error),
        Err(ModuleFailure::Terminated) => return Ok(DynamicOutcome::Terminated),
    };
    let namespace = module.get_module_namespace();
    if value.is_promise() {
        let helper = call_global_function(scope, "__zotakaModulePromise", &[value, namespace]);
        let Some(result) = helper else {
            return Err(PageError::new(
                PageErrorKind::Exception,
                "module result helper is unavailable",
            ));
        };
        let Ok(promise) = v8::Local::<v8::Promise>::try_from(result) else {
            return Err(PageError::new(
                PageErrorKind::Exception,
                "module result helper returned a non-promise",
            ));
        };
        return Ok(DynamicOutcome::Promise(promise));
    }
    let resolver = v8::PromiseResolver::new(scope).ok_or_else(|| {
        PageError::new(
            PageErrorKind::Exception,
            "failed to create dynamic import promise",
        )
    })?;
    let promise = resolver.get_promise(scope);
    resolver.resolve(scope, namespace);
    Ok(DynamicOutcome::Promise(promise))
}

pub(super) fn dynamic_import_callback<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    _host_defined_options: v8::Local<'s, v8::Data>,
    resource_name: v8::Local<'s, v8::Value>,
    specifier: v8::Local<'s, v8::String>,
    _import_attributes: v8::Local<'s, v8::FixedArray>,
) -> Option<v8::Local<'s, v8::Promise>> {
    let page_url = crate::host::try_with_host(|host| host.page.borrow().url().to_owned());
    let referrer = if resource_name.is_string() {
        let text = resource_name.to_rust_string_lossy(scope);
        if text.is_empty() {
            page_url.unwrap_or_default()
        } else {
            text
        }
    } else {
        page_url.unwrap_or_default()
    };
    let specifier_text = specifier.to_rust_string_lossy(scope);
    let outcome =
        crate::host::try_with_host(|host| import_dynamic(scope, host, &referrer, &specifier_text));
    match outcome {
        Some(Ok(DynamicOutcome::Promise(promise))) => Some(promise),
        Some(Ok(DynamicOutcome::Terminated)) | None => None,
        Some(Err(error)) => rejected_promise(scope, &error),
    }
}

pub(super) unsafe extern "C" fn import_meta_callback(
    context: v8::Local<v8::Context>,
    module: v8::Local<v8::Module>,
    meta: v8::Local<v8::Object>,
) {
    v8::callback_scope!(unsafe scope, context);
    let hash = module_hash(module);
    let meta_url = crate::host::try_with_host(|host| {
        let loader = host.loader.borrow();
        let key = loader.module_hashes.get(&hash)?;
        Some(
            loader
                .module_meta
                .get(key)
                .cloned()
                .unwrap_or_else(|| key.clone()),
        )
    })
    .flatten();
    let Some(meta_url) = meta_url else {
        return;
    };
    let url_key = v8::String::new(scope, "url").expect("meta url key");
    let url_value = v8::String::new(scope, &meta_url).expect("meta url value");
    let _ = meta.create_data_property(scope, url_key.into(), url_value.into());
    if let Some(resolve) =
        call_global_function(scope, "__zotakaImportMetaResolve", &[url_value.into()])
    {
        let resolve_key = v8::String::new(scope, "resolve").expect("meta resolve key");
        let _ = meta.create_data_property(scope, resolve_key.into(), resolve);
    }
}
