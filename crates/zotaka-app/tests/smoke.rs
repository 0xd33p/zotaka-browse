use std::process::Command;

#[test]
fn app_binary_help_lists_flags_and_rejects_unknown_arguments() {
    let binary = env!("CARGO_BIN_EXE_zotaka-app");
    let help = Command::new(binary)
        .arg("--help")
        .output()
        .expect("run --help");
    assert!(help.status.success());
    let stdout = String::from_utf8_lossy(&help.stdout);
    assert!(stdout.contains("--socket"), "{stdout}");
    assert!(stdout.contains("--session"), "{stdout}");

    let bad = Command::new(binary)
        .arg("--nope")
        .output()
        .expect("run bad flag");
    assert_eq!(bad.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(stderr.contains("unknown argument"), "{stderr}");
}
