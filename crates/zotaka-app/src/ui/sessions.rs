use eframe::egui;

use crate::model::SessionSummary;
use crate::ui::FAIL;

pub fn show(
    ui: &mut egui::Ui,
    sessions: &[SessionSummary],
    selected: Option<&str>,
    daemon_error: Option<&str>,
) -> Option<String> {
    let mut clicked = None;
    ui.heading("Sessions");
    ui.add_space(4.0);
    if let Some(error) = daemon_error {
        ui.colored_label(FAIL, format!("Daemon unavailable: {error}"));
        ui.add_space(4.0);
    }
    if sessions.is_empty() {
        ui.weak("No live sessions.");
        ui.add_space(4.0);
        ui.weak("Run `zotaka open <url>` to start one.");
        return None;
    }
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for session in sessions {
                let is_selected = selected == Some(session.id.as_str());
                let title = format!("{} · {}", session.id, session.display_title());
                let response = ui.add(egui::Button::selectable(
                    is_selected,
                    egui::RichText::new(title).strong(),
                ));
                if response.clicked() {
                    clicked = Some(session.id.clone());
                }
                let url = session.url();
                if !url.is_empty() {
                    ui.add(egui::Label::new(egui::RichText::new(url).small().weak()).truncate());
                }
                ui.small(format!(
                    "gen {} · rev {}",
                    session.generation(),
                    session.revision()
                ));
                ui.add_space(6.0);
            }
        });
    clicked
}
