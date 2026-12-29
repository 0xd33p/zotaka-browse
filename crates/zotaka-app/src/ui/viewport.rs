use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2};

use crate::frame::FrameUpdate;
use crate::model::{WatchStatus, WatchView, fit_rect, map_box};
use crate::ui::{ACCENT, FAIL};

const BACKDROP: Color32 = Color32::from_rgb(16, 17, 21);

pub fn show(
    ui: &mut egui::Ui,
    selected: Option<&str>,
    frame: Option<&FrameUpdate>,
    texture: Option<&egui::TextureHandle>,
    watch: &WatchView,
) {
    let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, BACKDROP);
    let center = rect.center();
    let Some(session) = selected else {
        painter.text(
            center,
            Align2::CENTER_CENTER,
            "Select a session to watch",
            FontId::proportional(18.0),
            Color32::from_gray(150),
        );
        return;
    };
    if let (Some(frame), Some(texture)) = (frame, texture) {
        draw_frame(&painter, rect, frame, texture);
        return;
    }
    let (text, color) = match &watch.status {
        WatchStatus::Error(error) => (format!("Cannot watch {session}: {error}"), FAIL),
        WatchStatus::Connecting => (format!("Connecting to {session}…"), Color32::from_gray(150)),
        WatchStatus::Live => (
            format!("Waiting for the first frame from {session}…"),
            Color32::from_gray(150),
        ),
        WatchStatus::Idle => ("Waiting for a frame…".to_owned(), Color32::from_gray(150)),
    };
    painter.text(
        center,
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(16.0),
        color,
    );
    if let Some(message) = &watch.message {
        painter.text(
            Pos2::new(center.x, center.y + 26.0),
            Align2::CENTER_CENTER,
            message,
            FontId::proportional(13.0),
            FAIL,
        );
    }
}

fn draw_frame(
    painter: &egui::Painter,
    rect: Rect,
    frame: &FrameUpdate,
    texture: &egui::TextureHandle,
) {
    let placement = fit_rect(
        rect.width(),
        rect.height(),
        frame.image.width,
        frame.image.height,
    );
    let origin = rect.min;
    let image_rect = Rect::from_min_size(
        Pos2::new(origin.x + placement.x, origin.y + placement.y),
        Vec2::new(placement.width, placement.height),
    );
    painter.image(
        texture.id(),
        image_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    painter.rect_stroke(
        image_rect,
        0.0,
        Stroke::new(1.0, Color32::from_gray(60)),
        StrokeKind::Outside,
    );
    if let Some(bounds) = frame.highlight {
        let mapped = map_box(placement, frame.image.width, frame.image.height, bounds);
        let highlight_rect = Rect::from_min_size(
            Pos2::new(origin.x + mapped.x, origin.y + mapped.y),
            Vec2::new(mapped.width.max(2.0), mapped.height.max(2.0)),
        );
        let clipped = highlight_rect.intersect(image_rect);
        if clipped.is_positive() {
            painter.rect_filled(
                clipped,
                0.0,
                Color32::from_rgba_unmultiplied(255, 186, 73, 48),
            );
            painter.rect_stroke(
                clipped.expand(1.0),
                0.0,
                Stroke::new(3.0, ACCENT),
                StrokeKind::Outside,
            );
        }
    }
    painter.text(
        Pos2::new(image_rect.left() + 8.0, image_rect.bottom() - 8.0),
        Align2::LEFT_BOTTOM,
        format!(
            "rev {} · {}x{}",
            frame.revision, frame.image.width, frame.image.height
        ),
        FontId::monospace(11.0),
        Color32::from_white_alpha(180),
    );
}
