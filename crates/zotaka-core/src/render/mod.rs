mod annotate;
mod image;
mod text;

use std::collections::HashMap;

use tiny_skia::{Paint, Pixmap, Rect, Transform};
use zotaka_protocol::{ErrorCode, ProtocolError, ScreenshotAnnotation};

use crate::css::StyleMap;
use crate::css::style::{ComputedStyle, Display};
use crate::dom::{Dom, NodeId};
use crate::layout::{LayoutBox, LayoutMap, TextEngine};
use crate::refs::Refs;
use crate::{VIEWPORT_HEIGHT, VIEWPORT_WIDTH};

pub struct RenderOutput {
    pub width: u32,
    pub height: u32,
    pub png: Vec<u8>,
    pub annotations: Vec<ScreenshotAnnotation>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_page(
    dom: &Dom,
    styles: &StyleMap,
    layout: &LayoutMap,
    refs: &mut Refs,
    engine: &mut TextEngine,
    page_url: &str,
    annotate: bool,
    fetch_image: &mut dyn FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<RenderOutput, ProtocolError> {
    let width = VIEWPORT_WIDTH as u32;
    let height = VIEWPORT_HEIGHT as u32;
    let mut canvas = Pixmap::new(width, height).ok_or_else(|| {
        ProtocolError::new(
            ErrorCode::Internal,
            "failed to allocate screenshot canvas".to_owned(),
        )
    })?;
    fill_rect(
        &mut canvas,
        0.0,
        0.0,
        width as f32,
        height as f32,
        [255, 255, 255, 255],
    );
    let mut painter = Painter {
        dom,
        styles,
        layout,
        engine,
        page_url,
        images: HashMap::new(),
    };
    paint_tree(&mut painter, &mut canvas, dom.document(), fetch_image);
    let annotations = if annotate {
        annotate::label_interactive(&mut canvas, dom, styles, layout, refs)
    } else {
        Vec::new()
    };
    let png = canvas.encode_png().map_err(|error| {
        ProtocolError::new(
            ErrorCode::Internal,
            format!("failed to encode screenshot PNG: {error}"),
        )
    })?;
    Ok(RenderOutput {
        width,
        height,
        png,
        annotations,
    })
}

struct Painter<'a> {
    dom: &'a Dom,
    styles: &'a StyleMap,
    layout: &'a LayoutMap,
    engine: &'a mut TextEngine,
    page_url: &'a str,
    images: HashMap<String, Option<Pixmap>>,
}

fn paint_tree(
    painter: &mut Painter<'_>,
    canvas: &mut Pixmap,
    id: NodeId,
    fetch_image: &mut dyn FnMut(&str) -> Result<Vec<u8>, String>,
) {
    if painter.dom.is_element(id) {
        let Some(style) = painter.styles.get(&id) else {
            return;
        };
        if style.display == Display::None {
            return;
        }
        let box_ = painter.layout.boxes.get(&id).copied();
        if let Some(box_) = box_ {
            draw_element_box(canvas, style, &box_);
            if painter.dom.local_name(id).as_deref() == Some("img") {
                image::draw_image(canvas, painter, id, style, &box_, fetch_image);
            }
            for run in painter
                .layout
                .text_runs
                .iter()
                .filter(|run| run.style_node == id)
            {
                text::draw_text_run(canvas, painter.engine, run, style);
            }
        }
    }
    for child in painter.dom.children(id) {
        if painter.dom.is_element(child) {
            paint_tree(painter, canvas, child, fetch_image);
        }
    }
}

fn draw_element_box(canvas: &mut Pixmap, style: &ComputedStyle, box_: &LayoutBox) {
    if box_.width <= 0.0 || box_.height <= 0.0 {
        return;
    }
    let background = style.background_color;
    if background.a > 0 {
        fill_rect(
            canvas,
            box_.x,
            box_.y,
            box_.width,
            box_.height,
            [background.r, background.g, background.b, background.a],
        );
    }
    let top = style.border.top;
    let right = style.border.right;
    let bottom = style.border.bottom;
    let left = style.border.left;
    let color = |value: Option<crate::css::Color>| {
        let resolved = value.unwrap_or(style.color);
        [resolved.r, resolved.g, resolved.b, resolved.a]
    };
    if top > 0.0 {
        fill_rect(
            canvas,
            box_.x,
            box_.y,
            box_.width,
            top,
            color(style.border_color.top),
        );
    }
    if bottom > 0.0 {
        fill_rect(
            canvas,
            box_.x,
            box_.y + box_.height - bottom,
            box_.width,
            bottom,
            color(style.border_color.bottom),
        );
    }
    if left > 0.0 {
        fill_rect(
            canvas,
            box_.x,
            box_.y,
            left,
            box_.height,
            color(style.border_color.left),
        );
    }
    if right > 0.0 {
        fill_rect(
            canvas,
            box_.x + box_.width - right,
            box_.y,
            right,
            box_.height,
            color(style.border_color.right),
        );
    }
}

fn fill_rect(canvas: &mut Pixmap, x: f32, y: f32, width: f32, height: f32, rgba: [u8; 4]) {
    if width <= 0.0 || height <= 0.0 || rgba[3] == 0 {
        return;
    }
    let Some(rect) = Rect::from_xywh(x, y, width, height) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]);
    canvas.fill_rect(rect, &paint, Transform::identity(), None);
}

fn blend_pixel(canvas: &mut Pixmap, x: i32, y: i32, rgba: [u8; 4], coverage: f32) {
    let (width, height) = (canvas.width() as i32, canvas.height() as i32);
    if x < 0 || y < 0 || x >= width || y >= height {
        return;
    }
    let scale = (rgba[3] as f32 / 255.0) * coverage.clamp(0.0, 1.0);
    if scale <= 0.0 {
        return;
    }
    let offset = ((y as u32 * canvas.width() + x as u32) * 4) as usize;
    let data = canvas.data_mut();
    let dst = &mut data[offset..offset + 4];
    let inv = 1.0 - scale;
    for channel in 0..4 {
        dst[channel] = (rgba[channel] as f32 * scale + dst[channel] as f32 * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
    }
}

fn blend_premultiplied_pixel(canvas: &mut Pixmap, x: i32, y: i32, source: [u8; 4]) {
    let (width, height) = (canvas.width() as i32, canvas.height() as i32);
    if x < 0 || y < 0 || x >= width || y >= height || source[3] == 0 {
        return;
    }
    let inv = 1.0 - source[3] as f32 / 255.0;
    let offset = ((y as u32 * canvas.width() + x as u32) * 4) as usize;
    let data = canvas.data_mut();
    let dst = &mut data[offset..offset + 4];
    for channel in 0..4 {
        dst[channel] = (source[channel] as f32 + dst[channel] as f32 * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
    }
}
