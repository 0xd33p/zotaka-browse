use std::sync::Arc;

use zotaka_core::Page;
use zotaka_js::{
    FetchedResource, NoWatchdog, PageRuntime, ScriptSettings, init_v8, startup_snapshot_bytes,
};
use zotaka_protocol::{ConsoleLevel, PageErrorKind, SnapshotOptions};

const URL: &str = "http://127.0.0.1:9/page.html";

fn runtime() -> PageRuntime {
    init_v8();
    let mut runtime = PageRuntime::new(Page::new(), Arc::new(NoWatchdog));
    runtime.prepare().expect("isolate from snapshot");
    runtime
}

fn resource(url: &str, body: Vec<u8>) -> FetchedResource {
    FetchedResource {
        url: url.to_owned(),
        status: 200,
        status_text: "OK".to_owned(),
        headers: Vec::new(),
        body,
    }
}

fn run<F>(html: &str, fetch: &mut F) -> PageRuntime
where
    F: FnMut(&str, &[(String, String)]) -> Result<FetchedResource, String>,
{
    let mut runtime = runtime();
    runtime
        .load_and_run(URL, html.as_bytes(), ScriptSettings::default(), fetch)
        .expect("navigate");
    runtime
}

fn no_fetch(_: &str, _: &[(String, String)]) -> Result<FetchedResource, String> {
    Err("no fetch in test".to_owned())
}

#[test]
fn isolate_loads_from_startup_snapshot() {
    assert!(startup_snapshot_bytes() > 0);
    let runtime = runtime();
    assert!(runtime.snapshot_loaded());
}

#[test]
fn script_rewrites_body_and_title() {
    let mut runtime = run(
        r#"<html><head><title>Before</title></head><body><main id="root"><p>Old</p></main>
        <script>
          document.title = "After";
          const root = document.getElementById("root");
          root.innerHTML = "<h1>Rewritten</h1><ul><li>One</li><li>Two</li></ul>";
          const item = document.createElement("p");
          item.textContent = "Appended";
          item.setAttribute("data-tag", "yes");
          document.body.appendChild(item);
          console.log("count", document.querySelectorAll("li").length);
        </script></body></html>"#,
        &mut no_fetch,
    );
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(snapshot.title, "After");
    assert!(snapshot.text.contains("title: After"));
    assert!(snapshot.text.contains("heading \"Rewritten\""));
    assert!(snapshot.text.contains("listitem \"One\""));
    assert!(snapshot.text.contains("paragraph \"Appended\""));
    assert!(
        snapshot.page_errors.is_empty(),
        "{:?}",
        snapshot.page_errors
    );
    assert_eq!(snapshot.console.len(), 1);
    assert_eq!(snapshot.console[0].level, ConsoleLevel::Log);
    assert_eq!(snapshot.console[0].message, "count 2");
}

#[test]
fn microtasks_run_before_timers_and_timers_are_ordered() {
    let mut runtime = run(
        r#"<html><head><title>Order</title></head><body><script>
          const log = [];
          setTimeout(() => { log.push("timeout"); console.log(log.join(",")); }, 0);
          Promise.resolve().then(() => log.push("promise"));
          queueMicrotask(() => log.push("microtask"));
          log.push("sync");
          console.log("first:" + log.join(","));
        </script></body></html>"#,
        &mut no_fetch,
    );
    let messages: Vec<String> = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot")
        .console
        .into_iter()
        .map(|entry| entry.message)
        .collect();
    assert_eq!(
        messages,
        vec![
            "first:sync".to_owned(),
            "sync,promise,microtask,timeout".to_owned()
        ]
    );
}

#[test]
fn script_errors_are_typed_page_errors() {
    let mut runtime = run(
        r#"<html><head><title>Errors</title></head><body>
        <script>throw new TypeError("broken widget");</script>
        <script>let x = ;</script>
        </body></html>"#,
        &mut no_fetch,
    );
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(snapshot.page_errors.len(), 2, "{:?}", snapshot.page_errors);
    let thrown = &snapshot.page_errors[0];
    assert_eq!(thrown.kind, PageErrorKind::Exception);
    assert!(thrown.message.contains("broken widget"), "{thrown:?}");
    assert_eq!(
        thrown.source.as_deref(),
        Some("http://127.0.0.1:9/page.html#script-0")
    );
    assert_eq!(thrown.line, Some(1));
    let syntax = &snapshot.page_errors[1];
    assert_eq!(syntax.kind, PageErrorKind::SyntaxError);
    assert!(syntax.message.contains("Unexpected"), "{syntax:?}");
}

#[test]
fn external_script_is_fetched_and_executed() {
    let mut runtime = runtime();
    let mut fetch = |url: &str, _: &[(String, String)]| {
        assert_eq!(url, "http://127.0.0.1:9/app.js");
        Ok(resource(
            url,
            b"document.title = 'External'; document.body.innerHTML = '<h1>From script</h1>';"
                .to_vec(),
        ))
    };
    runtime
        .load_and_run(
            URL,
            b"<html><head><title>Local</title></head><body><script src=\"/app.js\"></script></body></html>",
            ScriptSettings::default(),
            &mut fetch,
        )
        .expect("navigate");
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(snapshot.title, "External");
    assert!(snapshot.text.contains("heading \"From script\""));
    assert!(snapshot.page_errors.is_empty());
}

#[test]
fn inline_module_script_executes_and_updates_page() {
    let mut runtime = run(
        r#"<html><head><title>Module</title></head><body>
        <h1>Server</h1>
        <script type="module">
          document.title = "From Module";
          document.body.appendChild(document.createElement("p")).textContent = "module ran";
        </script>
        </body></html>"#,
        &mut no_fetch,
    );
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(snapshot.title, "From Module");
    assert!(snapshot.text.contains("heading \"Server\""));
    assert!(snapshot.text.contains("paragraph \"module ran\""));
    assert!(
        snapshot.page_errors.is_empty(),
        "{:?}",
        snapshot.page_errors
    );
}

#[test]
fn heap_cap_exhaustion_is_typed_and_page_stays_usable() {
    let mut runtime = runtime();
    let settings = ScriptSettings {
        timeout_ms: 5_000,
        heap_max_bytes: 16 * 1024 * 1024,
    };
    runtime
        .load_and_run(
            URL,
            b"<html><head><title>Heap</title></head><body><h1>Alive</h1><script>let held = []; while (true) { held.push('x'.repeat(1024)); }</script></body></html>",
            settings,
            &mut no_fetch,
        )
        .expect("navigate");
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(snapshot.page_errors.len(), 1, "{:?}", snapshot.page_errors);
    assert_eq!(snapshot.page_errors[0].kind, PageErrorKind::HeapLimit);
    assert!(snapshot.text.contains("heading \"Alive\""));
    runtime
        .load_and_run(
            URL,
            b"<html><head><title>Recovered</title></head><body><script>document.title = 'Recovered ' + (1 + 1);</script></body></html>",
            settings,
            &mut no_fetch,
        )
        .expect("second navigate");
    assert_eq!(
        runtime
            .snapshot(&SnapshotOptions::default())
            .expect("snapshot")
            .title,
        "Recovered 2"
    );
}

#[test]
fn invalid_query_selector_throws_script_error() {
    let mut runtime = run(
        r#"<html><head><title>Selector</title></head><body><script>
          try { document.querySelector(">>>"); } catch (error) { console.log("caught"); }
          document.title = "Caught";
        </script></body></html>"#,
        &mut no_fetch,
    );
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(snapshot.title, "Caught");
    assert!(
        snapshot.page_errors.is_empty(),
        "{:?}",
        snapshot.page_errors
    );
    assert_eq!(snapshot.console[0].message, "caught");
}

#[test]
fn forged_node_handles_do_not_panic_the_host() {
    let mut runtime = run(
        r#"<html><head><title>Forged</title></head><body><p id="real">Real</p><script>
          document.body.__handle = 1000000;
          const found = document.body.querySelector("p");
          const missing = document.body.getAttribute("id");
          const children = document.body.querySelectorAll("p").length;
          document.title = "Safe " + (found === null) + " " + (missing === null) + " " + children;
        </script></body></html>"#,
        &mut no_fetch,
    );
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(snapshot.title, "Safe true true 0");
    assert!(
        snapshot.page_errors.is_empty(),
        "{:?}",
        snapshot.page_errors
    );
}

#[test]
fn external_script_limits_become_network_page_errors() {
    let mut runtime = runtime();
    let mut fetches = 0usize;
    let mut fetch = |url: &str, _: &[(String, String)]| {
        fetches += 1;
        if url.ends_with("/big.js") {
            return Ok(resource(url, vec![b' '; 2 * 1024 * 1024 + 1]));
        }
        Ok(resource(
            url,
            b"document.title = String((Number(document.title) || 0) + 1);".to_vec(),
        ))
    };
    let mut html = String::from("<html><head><title>0</title></head><body>");
    html.push_str("<script src=\"/big.js\"></script>");
    for index in 0..zotaka_js::MAX_EXTERNAL_SCRIPTS {
        html.push_str(&format!("<script src=\"/s{index}.js\"></script>"));
    }
    html.push_str("</body></html>");
    runtime
        .load_and_run(URL, html.as_bytes(), ScriptSettings::default(), &mut fetch)
        .expect("navigate");
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(
        fetches,
        zotaka_js::MAX_EXTERNAL_SCRIPTS,
        "script count bound stops the 17th fetch"
    );
    let network_errors: Vec<_> = snapshot
        .page_errors
        .iter()
        .filter(|error| error.kind == PageErrorKind::Network)
        .collect();
    assert_eq!(network_errors.len(), 2, "{:?}", snapshot.page_errors);
    assert!(
        network_errors
            .iter()
            .any(|error| error.message.contains("exceeds"))
    );
    assert!(
        network_errors
            .iter()
            .any(|error| error.message.contains("limit exceeded"))
    );
    assert_eq!(
        snapshot.title,
        (zotaka_js::MAX_EXTERNAL_SCRIPTS - 1).to_string()
    );
}
