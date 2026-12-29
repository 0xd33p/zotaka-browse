use ab_glyph::{Font as _, FontRef, GlyphId, PxScale, ScaleFont, point};
use parley::PositionedLayoutItem;
use tiny_skia::Pixmap;

use super::blend_pixel;
use crate::css::ComputedStyle;
use crate::layout::{FONT_DATA, TextEngine, TextRun};

pub(super) fn draw_text_run(
    canvas: &mut Pixmap,
    engine: &mut TextEngine,
    run: &TextRun,
    style: &ComputedStyle,
) {
    if run.text.is_empty() || style.font_size <= 0.0 {
        return;
    }
    let max_width = (run.layout.width > 0.0).then_some(run.layout.width);
    let layout = engine.layout_glyphs(&run.text, style, max_width);
    let Ok(font) = FontRef::try_from_slice(FONT_DATA) else {
        return;
    };
    let scale = font_scale(&font, style.font_size);
    let color = style.color;
    for line in layout.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                continue;
            };
            for glyph in glyph_run.positioned_glyphs() {
                draw_glyph(
                    canvas,
                    &font,
                    scale,
                    glyph.id,
                    run.layout.x + glyph.x,
                    run.layout.y + glyph.y,
                    [color.r, color.g, color.b, color.a],
                );
            }
        }
    }
}

pub(super) fn draw_label(
    canvas: &mut Pixmap,
    label: &str,
    x: f32,
    baseline: f32,
    font_size: f32,
    rgba: [u8; 4],
) {
    let Ok(font) = FontRef::try_from_slice(FONT_DATA) else {
        return;
    };
    let scale = font_scale(&font, font_size);
    let scaled = font.as_scaled(scale);
    let mut cursor = x;
    for character in label.chars() {
        let id = scaled.glyph_id(character);
        draw_glyph(
            canvas,
            &font,
            scale,
            u32::from(id.0),
            cursor,
            baseline,
            rgba,
        );
        cursor += scaled.h_advance(id);
    }
}

fn font_scale(font: &FontRef<'_>, font_size: f32) -> PxScale {
    let units_per_em = font.units_per_em().unwrap_or(1000.0);
    let height = font.height_unscaled();
    let pixels = font_size * height / units_per_em;
    PxScale::from(pixels)
}

fn draw_glyph(
    canvas: &mut Pixmap,
    font: &FontRef<'_>,
    scale: PxScale,
    glyph_id: u32,
    x: f32,
    y: f32,
    rgba: [u8; 4],
) {
    let Ok(id) = u16::try_from(glyph_id) else {
        return;
    };
    let glyph = GlyphId(id).with_scale_and_position(scale, point(x, y));
    let Some(outlined) = font.outline_glyph(glyph) else {
        return;
    };
    let bounds = outlined.px_bounds();
    let origin_x = bounds.min.x as i32;
    let origin_y = bounds.min.y as i32;
    outlined.draw(|pixel_x, pixel_y, coverage| {
        blend_pixel(
            canvas,
            origin_x + pixel_x as i32,
            origin_y + pixel_y as i32,
            rgba,
            coverage,
        );
    });
}
