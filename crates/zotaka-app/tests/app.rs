use std::fs;
use std::path::Path;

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
fn desktop_entry_and_icons_match_the_app_id() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let desktop = root.join("packaging").join(format!("{APP_ID}.desktop"));
    assert_eq!(
        desktop.file_name().and_then(|name| name.to_str()),
        Some(format!("{APP_ID}.desktop").as_str())
    );
    let text = fs::read_to_string(&desktop).expect("packaging desktop entry");
    let fields: Vec<&str> = text.lines().map(str::trim).collect();
    for expected in [
        "[Desktop Entry]",
        "Type=Application",
        "Exec=zotaka-app",
        "Icon=zotaka-app",
        "StartupWMClass=zotaka-app",
        "Terminal=false",
        "Categories=Network;WebBrowser;",
    ] {
        assert!(
            fields.contains(&expected),
            "desktop entry missing {expected}"
        );
    }
    let svg = root.join(format!(
        "packaging/icons/hicolor/scalable/apps/{APP_ID}.svg"
    ));
    assert!(svg.is_file(), "missing {}", svg.display());
    for size in [32u32, 48, 64, 128, 256] {
        let png = root.join(format!(
            "packaging/icons/hicolor/{size}x{size}/apps/{APP_ID}.png"
        ));
        let bytes = fs::read(&png).unwrap_or_else(|error| panic!("{}: {error}", png.display()));
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
        assert_eq!((width, height), (size, size), "{}", png.display());
    }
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
