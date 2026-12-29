use eframe::egui;

use crate::model::{WatchStatus, WatchView};
use crate::ui::{FAIL, OK};

pub fn show(ui: &mut egui::Ui, watch: &WatchView) {
    ui.horizontal(|ui| {
        ui.heading("Timeline");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.small(format!("{} actions", watch.timeline.rows.len()));
        });
    });
    if let Some(session) = &watch.session {
        ui.small(format!(
            "{} · gen {} · rev {}",
            session, watch.generation, watch.revision
        ));
        if !watch.title.is_empty() {
            ui.small(egui::RichText::new(&watch.title).strong());
        }
        if !watch.url.is_empty() {
            ui.add(egui::Label::new(egui::RichText::new(&watch.url).small().weak()).truncate());
        }
    } else {
        ui.weak("No session selected");
    }
    if let WatchStatus::Error(error) = &watch.status {
        ui.colored_label(FAIL, error);
    }
    if let Some(message) = &watch.message {
        ui.colored_label(FAIL, message);
    }
    ui.separator();
    if watch.timeline.rows.is_empty() {
        ui.weak("Actions will appear here as the agent runs them.");
        return;
    }
    egui::ScrollArea::vertical()
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (index, row) in watch.timeline.rows.iter().enumerate() {
                let target = row.target_label();
                let label = if target.is_empty() {
                    row.op.clone()
                } else {
                    format!("{} {}", row.op, target)
                };
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("{}. {}", index + 1, label)).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let color = if row.ok { OK } else { FAIL };
                        ui.colored_label(color, row.status_label());
                        ui.weak(format!("{}ms", row.duration_ms));
                    });
                });
                let reference = row
                    .reference
                    .as_deref()
                    .map(|reference| format!("ref {reference} · "))
                    .unwrap_or_default();
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!(
                            "{reference}{} · rev {}",
                            row.url, row.revision
                        ))
                        .small()
                        .weak(),
                    )
                    .truncate(),
                );
                if let Some(error) = &row.error {
                    ui.colored_label(FAIL, egui::RichText::new(error).small());
                }
                ui.add_space(4.0);
                ui.separator();
            }
        });
}
