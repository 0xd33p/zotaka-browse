use std::process::Command;

use base64::Engine as _;
use serde_json::Value;

use crate::support::{DaemonGuard, FixtureServer, find_ref, run_cli, stderr_of, stdout_of};

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

fn png_dimensions(bytes: &[u8]) -> (u32, u32) {
    assert_eq!(&bytes[..8], PNG_SIGNATURE);
    let width = u32::from_be_bytes(bytes[16..20].try_into().expect("width"));
    let height = u32::from_be_bytes(bytes[20..24].try_into().expect("height"));
    (width, height)
}

#[test]
fn screenshot_writes_png_and_json_with_annotations() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let open = run_cli(&[
        "open",
        &server.url("/screenshot.html"),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(open.status.success(), "stderr: {}", stderr_of(&open));
    let opened: Value = serde_json::from_str(&stdout_of(&open)).expect("open json");
    let session = opened["session"].as_str().expect("session").to_owned();
    let snapshot = opened["snapshot"].as_str().expect("snapshot");
    let button_ref = find_ref(snapshot, "button", "Action");

    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("annotated.png");
    let out_arg = out.to_string_lossy().into_owned();
    let annotated = run_cli(&[
        "screenshot",
        "--annotate",
        "--out",
        &out_arg,
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(
        annotated.status.success(),
        "stdout: {} stderr: {}",
        stdout_of(&annotated),
        stderr_of(&annotated)
    );
    let value: Value = serde_json::from_str(&stdout_of(&annotated)).expect("screenshot json");
    assert_eq!(value["session"], session);
    assert_eq!(value["url"], server.url("/screenshot.html"));
    assert_eq!(value["title"], "Screenshot Fixture");
    assert_eq!(value["width"], 1280);
    assert_eq!(value["height"], 800);
    assert_eq!(value["format"], "png");
    assert_eq!(value["path"], out_arg);
    let annotations = value["annotations"].as_array().expect("annotations");
    assert_eq!(annotations.len(), 3, "{value}");
    assert_eq!(annotations[0]["number"], 1);
    assert_eq!(annotations[0]["role"], "link");
    assert_eq!(annotations[1]["number"], 2);
    assert_eq!(annotations[1]["role"], "button");
    assert_eq!(annotations[1]["ref"], button_ref);
    assert_eq!(annotations[2]["role"], "textbox");
    let png_base64 = value["imageBase64"].as_str().expect("imageBase64");
    let image = base64::engine::general_purpose::STANDARD
        .decode(png_base64.as_bytes())
        .expect("base64 image");
    let written = std::fs::read(&out).expect("written screenshot");
    assert_eq!(written, image);
    assert_eq!(png_dimensions(&written), (1280, 800));

    let plain = dir.path().join("plain.png");
    let plain_arg = plain.to_string_lossy().into_owned();
    let human = run_cli(&["screenshot", "--out", &plain_arg, "--socket", &socket]);
    assert!(human.status.success(), "stderr: {}", stderr_of(&human));
    let human_text = stdout_of(&human);
    assert!(
        human_text.contains(&format!("wrote {plain_arg} (1280x800)")),
        "{human_text}"
    );
    assert_eq!(human_text.lines().count(), 1, "{human_text}");
    let written_plain = std::fs::read(&plain).expect("written plain screenshot");
    assert_eq!(png_dimensions(&written_plain), (1280, 800));
}

#[test]
fn screenshot_defaults_to_screenshot_png_in_current_directory() {
    let server = FixtureServer::start();
    let guard = DaemonGuard::new();
    let socket = guard.socket_arg();
    let open = run_cli(&[
        "open",
        &server.url("/styled.html"),
        "--json",
        "--socket",
        &socket,
    ]);
    assert!(open.status.success(), "stderr: {}", stderr_of(&open));
    let dir = tempfile::tempdir().expect("tempdir");
    let output = Command::new(env!("CARGO_BIN_EXE_zotaka"))
        .args(["screenshot", "--json", "--socket", &socket])
        .current_dir(dir.path())
        .env_remove("ZOTAKA_SOCKET")
        .env_remove("ZOTAKA_DAEMON_BIN")
        .output()
        .expect("run zotaka");
    assert!(output.status.success(), "stderr: {}", stderr_of(&output));
    let value: Value = serde_json::from_str(&stdout_of(&output)).expect("screenshot json");
    let path = dir.path().join("screenshot.png");
    assert_eq!(value["path"], "screenshot.png");
    let bytes = std::fs::read(&path).expect("default screenshot file");
    assert_eq!(png_dimensions(&bytes), (1280, 800));
    assert!(
        value["annotations"]
            .as_array()
            .expect("annotations")
            .is_empty()
    );
}

#[test]
fn screenshot_without_session_returns_typed_error() {
    let guard = DaemonGuard::new();
    let output = run_cli(&["screenshot", "--json", "--socket", &guard.socket_arg()]);
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    let value: Value = serde_json::from_str(&stdout_of(&output)).expect("error json");
    assert_eq!(value["code"], "not_found");
    assert_eq!(value["retryable"], false);
    assert!(stderr_of(&output).contains("not_found"));
}
