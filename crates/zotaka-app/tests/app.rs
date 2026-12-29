use zotaka_app::{APP_ID, args, native_options};

#[test]
fn app_id_matches_the_desktop_basename_and_disables_persistence() {
    assert_eq!(APP_ID, "zotaka-app");
    let options = native_options();
    assert_eq!(options.viewport.app_id.as_deref(), Some("zotaka-app"));
    assert_eq!(
        options.viewport.app_id.as_deref(),
        Some(env!("CARGO_PKG_NAME"))
    );
    assert!(!options.persist_window);
    assert!(options.persistence_path.is_none());
    assert!(matches!(options.renderer, eframe::Renderer::Wgpu));
}

#[test]
fn app_arguments_parse_socket_session_and_help() {
    let parsed = args::parse([
        "--socket".to_owned(),
        "/tmp/zotaka.sock".to_owned(),
        "--session".to_owned(),
        "s7".to_owned(),
    ])
    .expect("args");
    assert_eq!(parsed.socket, Some("/tmp/zotaka.sock".into()));
    assert_eq!(parsed.session.as_deref(), Some("s7"));
    assert!(!parsed.help);
    assert!(args::parse(["--help".to_owned()]).unwrap().help);
    assert!(args::parse(["--socket".to_owned()]).is_err());
    assert!(args::parse(["--session".to_owned()]).is_err());
    assert!(args::parse(["--bogus".to_owned()]).is_err());
    assert!(args::usage().contains("--socket"));
    assert!(args::usage().contains("--session"));
}
