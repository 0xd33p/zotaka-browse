use std::fs;
use std::os::unix::fs::PermissionsExt;

use serde_json::Value;

use crate::support::{DaemonGuard, FixtureServer, run_cli, stderr_of, stdout_of};

#[test]
fn state_export_and_import_round_trip_through_cli_files() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let open = run_cli(&[
        "open",
        &server.url("/state.html"),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(open.status.success(), "stderr: {}", stderr_of(&open));
    let opened: Value = serde_json::from_str(&stdout_of(&open)).expect("open json");
    let session = opened["session"].as_str().expect("session").to_owned();
    assert_eq!(opened["title"], "State Reloaded");

    let exported = run_cli(&["state", "export", "--json", "--socket", &socket]);
    assert!(
        exported.status.success(),
        "stderr: {}",
        stderr_of(&exported)
    );
    let document: Value = serde_json::from_str(&stdout_of(&exported)).expect("export json");
    let origin = server.url("");
    assert_eq!(document["session"], session);
    assert_eq!(
        document["cookie_jar"].as_array().expect("cookie jar").len(),
        3
    );
    assert_eq!(document["local_storage"][origin.as_str()]["theme"], "dark");

    let directory = tempfile::tempdir().expect("tempdir");
    let path = directory.path().join("profile.json");
    let path_arg = path.to_string_lossy().into_owned();
    let written = run_cli(&["state", "export", "--out", &path_arg, "--socket", &socket]);
    assert!(written.status.success(), "stderr: {}", stderr_of(&written));
    assert!(stdout_of(&written).contains(&path_arg));
    let mode = fs::metadata(&path)
        .expect("exported metadata")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600);
    let saved: Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("exported state")).expect("json");
    assert_eq!(saved["session"], session);
    assert_eq!(saved["local_storage"][origin.as_str()]["theme"], "dark");

    let second = run_cli(&[
        "open",
        &server.url("/fixture.html"),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(second.status.success(), "stderr: {}", stderr_of(&second));
    let second_open: Value = serde_json::from_str(&stdout_of(&second)).expect("second open");
    let second_session = second_open["session"].as_str().expect("second session");
    assert_ne!(second_session, session);

    let imported = run_cli(&[
        "state",
        "import",
        &path_arg,
        "--session",
        second_session,
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(
        imported.status.success(),
        "stderr: {}",
        stderr_of(&imported)
    );
    let result: Value = serde_json::from_str(&stdout_of(&imported)).expect("import json");
    assert_eq!(result["session"], second_session);
    assert_eq!(result["imported"], true);
    assert_eq!(result["cookies"], 3);
    assert_eq!(result["local_storage_origins"], 1);

    let imported_human = run_cli(&[
        "state",
        "import",
        &path_arg,
        "--session",
        second_session,
        "--socket",
        &socket,
    ]);
    assert!(
        imported_human.status.success(),
        "stderr: {}",
        stderr_of(&imported_human)
    );
    let human = stdout_of(&imported_human);
    assert!(human.contains("imported 3 cookies"), "{human}");
    for secret in ["cookievalue", "hidden", "client=one"] {
        assert!(
            !human.contains(secret),
            "import output leaked {secret}: {human}"
        );
    }

    let cookies = run_cli(&[
        "cookies",
        "--session",
        second_session,
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(cookies.status.success(), "stderr: {}", stderr_of(&cookies));
    let jar: Value = serde_json::from_str(&stdout_of(&cookies)).expect("cookies json");
    assert!(
        jar["cookies"]
            .as_array()
            .expect("cookies")
            .iter()
            .any(|cookie| cookie["name"] == "client" && cookie["value"] == "one"),
        "{jar}"
    );
    let storage = run_cli(&[
        "storage",
        "--session",
        second_session,
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(storage.status.success(), "stderr: {}", stderr_of(&storage));
    let stored: Value = serde_json::from_str(&stdout_of(&storage)).expect("storage json");
    assert_eq!(stored["localStorage"][origin.as_str()]["theme"], "dark");
    assert!(
        stored["sessionStorage"]
            .as_object()
            .expect("session storage")
            .is_empty(),
        "{stored}"
    );
}

#[test]
fn state_import_missing_or_malformed_file_fails_typed() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let open = run_cli(&[
        "open",
        &server.url("/fixture.html"),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(open.status.success(), "stderr: {}", stderr_of(&open));

    let directory = tempfile::tempdir().expect("tempdir");
    let missing = directory.path().join("missing.json");
    let missing_arg = missing.to_string_lossy().into_owned();
    let output = run_cli(&[
        "state",
        "import",
        &missing_arg,
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(!output.status.success());
    let value: Value = serde_json::from_str(&stdout_of(&output)).expect("missing json");
    assert_eq!(value["code"], "not_found");

    let malformed = directory.path().join("bad.json");
    fs::write(&malformed, "{not json").expect("write malformed");
    let malformed_arg = malformed.to_string_lossy().into_owned();
    let output = run_cli(&[
        "state",
        "import",
        &malformed_arg,
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(!output.status.success());
    let value: Value = serde_json::from_str(&stdout_of(&output)).expect("malformed json");
    assert_eq!(value["code"], "malformed_json");
}
