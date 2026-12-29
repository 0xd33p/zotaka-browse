use std::sync::Arc;

use zotaka_core::Page;
use zotaka_js::{FetchedResource, NoWatchdog, PageRuntime, ScriptSettings, init_v8};

pub const URL: &str = "http://127.0.0.1:9/page.html";

pub fn runtime_with(html: &str, settings: ScriptSettings) -> PageRuntime {
    init_v8();
    let mut runtime = PageRuntime::new(Page::new(), Arc::new(NoWatchdog));
    runtime.prepare().expect("isolate");
    let mut no_fetch = |_: &str, _: &[(String, String)]| -> Result<FetchedResource, String> {
        Err("no fetch in test".to_owned())
    };
    runtime
        .load_and_run(URL, html.as_bytes(), settings, &mut no_fetch)
        .expect("navigate");
    runtime
}

pub fn paragraph_line<'a>(snapshot: &'a str, name: &str) -> &'a str {
    let needle = format!("paragraph \"{name}\"");
    snapshot
        .lines()
        .find(|line| line.contains(&needle))
        .unwrap_or_else(|| panic!("missing {needle} in:\n{snapshot}"))
}

pub fn paragraph_text<'a>(snapshot: &'a str, prefix: &str) -> &'a str {
    let line = snapshot
        .lines()
        .find(|line| line.contains(&format!("paragraph \"{prefix}")))
        .unwrap_or_else(|| panic!("missing paragraph starting with {prefix} in:\n{snapshot}"));
    let start = line.find("\"").expect("quote") + 1;
    let rest = &line[start..];
    let end = rest.find('"').expect("closing quote");
    &rest[..end]
}
