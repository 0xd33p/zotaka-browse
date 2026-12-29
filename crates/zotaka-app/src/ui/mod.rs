mod sessions;
mod timeline;
mod viewport;

use std::time::Duration;

use eframe::egui;

use crate::args::AppArgs;
use crate::frame::FrameUpdate;
use crate::watch::Watcher;

pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(255, 186, 73);
pub const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 150);
pub const FAIL: egui::Color32 = egui::Color32::from_rgb(255, 120, 120);

pub struct ZotakaApp {
    watcher: Watcher,
    selected: Option<String>,
    frame: Option<FrameUpdate>,
    texture: Option<egui::TextureHandle>,
    socket_label: String,
}

impl ZotakaApp {
    pub fn new(context: &eframe::CreationContext<'_>, args: AppArgs) -> Self {
        context.egui_ctx.set_visuals(egui::Visuals::dark());
        let socket_path = crate::args::socket_path(&args);
        let watcher = Watcher::spawn(socket_path.clone(), args.session.clone());
        Self {
            watcher,
            selected: args.session,
            frame: None,
            texture: None,
            socket_label: socket_path.display().to_string(),
        }
    }

    fn pump_frame(&mut self, context: &egui::Context) {
        let Some(update) = self.watcher.frames().take() else {
            return;
        };
        if Some(update.session.as_str()) != self.selected.as_deref() {
            return;
        }
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [update.image.width as usize, update.image.height as usize],
            &update.image.rgba,
        );
        match &mut self.texture {
            Some(handle) => handle.set(image, egui::TextureOptions::LINEAR),
            None => {
                self.texture = Some(context.load_texture(
                    "zotaka-viewport",
                    image,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
        self.frame = Some(update);
    }

    fn select(&mut self, session: String) {
        if self.selected.as_deref() == Some(session.as_str()) {
            return;
        }
        self.frame = None;
        self.selected = Some(session.clone());
        self.watcher.select(Some(session));
    }
}

impl eframe::App for ZotakaApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        self.pump_frame(&context);
        context.request_repaint_after(Duration::from_millis(100));
        let shared = self.watcher.shared();
        let sessions_list = shared.sessions();
        let daemon_error = shared.daemon_error();
        let watch = shared.watch();

        egui::Panel::top("top-bar").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Zotaka Browse").strong().color(ACCENT));
                ui.separator();
                match &daemon_error {
                    Some(error) => {
                        ui.colored_label(FAIL, format!("Daemon unavailable · {error}"));
                    }
                    None => {
                        ui.colored_label(
                            OK,
                            format!("Daemon connected · {} session(s)", sessions_list.len()),
                        );
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small(format!("wgpu · {}", self.socket_label));
                });
            });
            ui.add_space(4.0);
        });

        let mut clicked: Option<String> = None;
        egui::Panel::left("sessions-panel")
            .default_size(230.0)
            .min_size(170.0)
            .max_size(360.0)
            .resizable(true)
            .show(ui, |ui| {
                clicked = sessions::show(
                    ui,
                    &sessions_list,
                    self.selected.as_deref(),
                    daemon_error.as_deref(),
                );
            });
        egui::Panel::right("timeline-panel")
            .default_size(360.0)
            .min_size(240.0)
            .max_size(640.0)
            .resizable(true)
            .show(ui, |ui| timeline::show(ui, &watch));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(16, 17, 21)))
            .show(ui, |ui| {
                viewport::show(
                    ui,
                    self.selected.as_deref(),
                    self.frame.as_ref(),
                    self.texture.as_ref(),
                    &watch,
                );
            });

        if let Some(session) = clicked {
            self.select(session);
        }
    }
}
