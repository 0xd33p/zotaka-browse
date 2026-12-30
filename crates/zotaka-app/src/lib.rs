pub mod args;
pub mod client;
pub mod daemon;
pub mod frame;
pub mod model;
pub mod ui;
pub mod watch;

pub const APP_ID: &str = "zotaka-app";
pub const WINDOW_TITLE: &str = "Zotaka";

pub fn native_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_app_id(APP_ID)
            .with_title(WINDOW_TITLE)
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([720.0, 480.0]),
        renderer: eframe::Renderer::Wgpu,
        persist_window: false,
        persistence_path: None,
        ..Default::default()
    }
}
