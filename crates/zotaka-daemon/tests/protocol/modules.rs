use crate::support::{FixtureServer, open, session_status, snapshot, start_daemon};

#[test]
fn esm_spa_imports_data_module_fetches_json_and_renders_list() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/esm-spa.html"));
    assert_eq!(act.title, "ESM Rendered");
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    let result = snapshot(&daemon, &act.session);
    assert_eq!(result.title, "ESM Rendered");
    let text = &result.snapshot;
    assert!(
        text.contains("- paragraph \"Loaded 3\""),
        "snapshot:\n{text}"
    );
    assert!(text.contains("ESM Items (3)"), "snapshot:\n{text}");
    assert!(
        text.contains("- listitem \"Alpha - ready\""),
        "snapshot:\n{text}"
    );
    assert!(
        text.contains("- listitem \"Bravo - pending\""),
        "snapshot:\n{text}"
    );
    assert!(
        text.contains("- listitem \"Charlie - ready\""),
        "snapshot:\n{text}"
    );
    assert!(result.page_errors.is_empty(), "{:?}", result.page_errors);
    let status = session_status(&daemon, &act.session);
    assert_eq!(status["worker"]["socket_denied"].as_bool(), Some(true));
}

#[test]
fn import_map_dynamic_import_import_meta_and_inline_modules_work() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/esm-features.html"));
    assert_eq!(act.title, "ESM Features");
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    let result = snapshot(&daemon, &act.session);
    let text = &result.snapshot;
    assert!(
        text.contains("- paragraph \"static:from-import-map\""),
        "snapshot:\n{text}"
    );
    assert!(
        text.contains("- paragraph \"dynamic:pkg-util\""),
        "snapshot:\n{text}"
    );
    assert!(
        text.contains(&format!(
            "- paragraph \"meta:{}\"",
            server.url("/esm-features.js")
        )),
        "snapshot:\n{text}"
    );
    assert!(
        text.contains(&format!(
            "- paragraph \"resolve:{}\"",
            server.url("/esm-lib.js")
        )),
        "snapshot:\n{text}"
    );
    assert!(
        text.contains("- paragraph \"classic:classic-dynamic\""),
        "snapshot:\n{text}"
    );
    assert!(
        text.contains("- paragraph \"inline:ESM Items\""),
        "snapshot:\n{text}"
    );
    assert!(result.page_errors.is_empty(), "{:?}", result.page_errors);
}

#[test]
fn import_map_scopes_resolve_against_the_referrer() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/esm-scopes.html"));
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    let result = snapshot(&daemon, &act.session);
    let text = &result.snapshot;
    assert!(
        text.contains("- paragraph \"scoped:scoped-import-map\""),
        "snapshot:\n{text}"
    );
    assert!(
        text.contains("- paragraph \"root:from-import-map\""),
        "snapshot:\n{text}"
    );
}

#[test]
fn module_cycles_evaluate_and_share_bindings() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/esm-cycle.html"));
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    let result = snapshot(&daemon, &act.session);
    assert!(
        result.snapshot.contains("- paragraph \"cycle:AB:AB\""),
        "snapshot:\n{}",
        result.snapshot
    );
}
