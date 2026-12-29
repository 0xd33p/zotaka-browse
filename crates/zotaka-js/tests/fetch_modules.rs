use std::sync::Arc;

use zotaka_core::Page;
use zotaka_js::{
    FetchedResource, MAX_FETCH_REQUESTS, MAX_MODULES, NoWatchdog, PageRuntime, ScriptSettings,
    init_v8,
};
use zotaka_protocol::{PageErrorKind, SnapshotOptions};

const URL: &str = "http://127.0.0.1:9/page.html";

fn resource(url: &str, body: Vec<u8>) -> FetchedResource {
    FetchedResource {
        url: url.to_owned(),
        status: 200,
        status_text: "OK".to_owned(),
        headers: vec![("content-type".to_owned(), "application/json".to_owned())],
        body,
    }
}

fn runtime() -> PageRuntime {
    init_v8();
    let mut runtime = PageRuntime::new(Page::new(), Arc::new(NoWatchdog));
    runtime.prepare().expect("isolate from snapshot");
    runtime
}

#[test]
fn fetch_requests_are_bounded_per_navigation_and_handled_rejections_stay_clean() {
    let mut runtime = runtime();
    let mut broker_calls = 0usize;
    let mut fetch = |url: &str, _: &[(String, String)]| {
        broker_calls += 1;
        Ok(resource(url, b"{}".to_vec()))
    };
    let html = r#"<html><head><title>Limit</title></head><body>
    <script type="module">
      const outcomes = [];
      for (let index = 0; index < 40; index += 1) {
        outcomes.push(
          fetch("/data.json").then(
            function () { return "ok"; },
            function () { return "err"; },
          ),
        );
      }
      const values = await Promise.all(outcomes);
      document.title =
        values.filter(function (value) { return value === "ok"; }).length +
        ":" +
        values.filter(function (value) { return value === "err"; }).length;
    </script></body></html>"#;
    runtime
        .load_and_run(URL, html.as_bytes(), ScriptSettings::default(), &mut fetch)
        .expect("navigate");
    assert_eq!(broker_calls, MAX_FETCH_REQUESTS);
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(
        snapshot.title,
        format!("{MAX_FETCH_REQUESTS}:{}", 40 - MAX_FETCH_REQUESTS)
    );
    assert!(
        snapshot.page_errors.is_empty(),
        "{:?}",
        snapshot.page_errors
    );
}

#[test]
fn module_graph_is_bounded_per_navigation() {
    let mut runtime = runtime();
    let mut fetches = 0usize;
    let mut fetch = |url: &str, _: &[(String, String)]| {
        fetches += 1;
        let file = url.rsplit('/').next().unwrap_or("m0.js");
        let index: usize = file
            .trim_start_matches('m')
            .trim_end_matches(".js")
            .parse()
            .expect("module index");
        let body = format!(
            "import \"./m{next}.js\";\nexport const v{index} = {index};",
            next = index + 1
        );
        Ok(resource(url, body.into_bytes()))
    };
    let html = r#"<html><head><title>Limit</title></head><body>
    <h1>Static survives</h1>
    <script type="module" src="/m0.js"></script>
    </body></html>"#;
    runtime
        .load_and_run(URL, html.as_bytes(), ScriptSettings::default(), &mut fetch)
        .expect("navigate");
    assert_eq!(fetches, MAX_MODULES);
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(snapshot.page_errors.len(), 1, "{:?}", snapshot.page_errors);
    let error = &snapshot.page_errors[0];
    assert_eq!(error.kind, PageErrorKind::Network);
    assert!(error.message.contains("module limit exceeded"), "{error:?}");
    assert_eq!(error.source.as_deref(), Some("http://127.0.0.1:9/m32.js"));
    assert!(snapshot.text.contains("- heading \"Static survives\""));
}

#[test]
fn repeated_failing_dynamic_imports_are_bounded_and_cached() {
    let mut runtime = runtime();
    let mut broker_calls = 0usize;
    let mut fetch = |_: &str, _: &[(String, String)]| -> Result<FetchedResource, String> {
        broker_calls += 1;
        Err("missing".to_owned())
    };
    let html = r#"<html><head><title>Limit</title></head><body>
    <script type="module">
      const outcomes = [];
      for (let index = 0; index < 40; index += 1) {
        outcomes.push(
          import("/missing-" + index + ".js").then(
            function () { return "ok"; },
            function () { return "err"; },
          ),
        );
      }
      const values = await Promise.all(outcomes);
      const repeat = await import("/missing-0.js").then(
        function () { return "ok"; },
        function () { return "cached"; },
      );
      document.title =
        values.filter(function (value) { return value === "err"; }).length + ":" + repeat;
    </script></body></html>"#;
    runtime
        .load_and_run(URL, html.as_bytes(), ScriptSettings::default(), &mut fetch)
        .expect("navigate");
    assert_eq!(broker_calls, MAX_MODULES - 1);
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(snapshot.title, "40:cached");
    assert!(
        snapshot.page_errors.is_empty(),
        "{:?}",
        snapshot.page_errors
    );
}

#[test]
fn oversized_dependency_module_is_a_network_page_error() {
    let mut runtime = runtime();
    let mut fetch = |url: &str, _: &[(String, String)]| {
        if url.ends_with("/root.js") {
            Ok(resource(url, b"import \"./big.js\";".to_vec()))
        } else {
            Ok(resource(url, vec![b' '; 2 * 1024 * 1024 + 1]))
        }
    };
    let html = r#"<html><head><title>Limit</title></head><body>
    <h1>Static survives</h1>
    <script type="module" src="/root.js"></script>
    </body></html>"#;
    runtime
        .load_and_run(URL, html.as_bytes(), ScriptSettings::default(), &mut fetch)
        .expect("navigate");
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(snapshot.page_errors.len(), 1, "{:?}", snapshot.page_errors);
    let error = &snapshot.page_errors[0];
    assert_eq!(error.kind, PageErrorKind::Network);
    assert!(error.message.contains("module exceeds"), "{error:?}");
    assert_eq!(error.source.as_deref(), Some("http://127.0.0.1:9/big.js"));
}

#[test]
fn runtime_syntax_error_rejection_stays_an_exception() {
    let mut runtime = runtime();
    let mut no_fetch = |_: &str, _: &[(String, String)]| -> Result<FetchedResource, String> {
        Err("no fetch".to_owned())
    };
    let html = r#"<html><head><title>Rejection</title></head><body>
    <script>Promise.reject(new SyntaxError("json bad"));</script>
    </body></html>"#;
    runtime
        .load_and_run(
            URL,
            html.as_bytes(),
            ScriptSettings::default(),
            &mut no_fetch,
        )
        .expect("navigate");
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert_eq!(snapshot.page_errors.len(), 1, "{:?}", snapshot.page_errors);
    let error = &snapshot.page_errors[0];
    assert_eq!(error.kind, PageErrorKind::Exception);
    assert!(error.message.contains("json bad"), "{error:?}");
}
