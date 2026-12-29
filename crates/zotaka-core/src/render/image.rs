use tiny_skia::Pixmap;
use url::Url;

use super::{Painter, blend_premultiplied_pixel};
use crate::css::ComputedStyle;
use crate::css::value::Length;
use crate::dom::NodeId;
use crate::layout::LayoutBox;

pub(crate) const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;
pub(crate) const MAX_IMAGES_PER_SCREENSHOT: usize = 32;

pub(super) fn draw_image(
    canvas: &mut Pixmap,
    painter: &mut Painter<'_>,
    id: NodeId,
    style: &ComputedStyle,
    box_: &LayoutBox,
    fetch_image: &mut dyn FnMut(&str) -> Result<Vec<u8>, String>,
) {
    let left = box_.x + style.border.left + length_px(style.padding.left);
    let top = box_.y + style.border.top + length_px(style.padding.top);
    let right = box_.x + box_.width - style.border.right - length_px(style.padding.right);
    let bottom = box_.y + box_.height - style.border.bottom - length_px(style.padding.bottom);
    let width = right - left;
    let height = bottom - top;
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let Some(source) = painter
        .dom
        .attribute(id, "src")
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
    else {
        return;
    };
    let Some(resolved) = resolve_url(painter.page_url, &source) else {
        return;
    };
    if !painter.images.contains_key(&resolved) {
        if painter.images.len() >= MAX_IMAGES_PER_SCREENSHOT {
            return;
        }
        let decoded = fetch_image(&resolved)
            .ok()
            .filter(|bytes| bytes.len() <= MAX_IMAGE_BYTES)
            .and_then(|bytes| Pixmap::decode_png(&bytes).ok());
        painter.images.insert(resolved.clone(), decoded);
    }
    let Some(Some(image)) = painter.images.get(&resolved) else {
        return;
    };
    blit_scaled(canvas, image, left, top, width, height);
}

fn resolve_url(page_url: &str, source: &str) -> Option<String> {
    if let Ok(absolute) = Url::parse(source) {
        return matches!(absolute.scheme(), "http" | "https").then(|| absolute.to_string());
    }
    let base = Url::parse(page_url).ok()?;
    let joined = base.join(source).ok()?;
    matches!(joined.scheme(), "http" | "https").then(|| joined.to_string())
}

fn length_px(value: Length) -> f32 {
    match value {
        Length::Px(px) => px,
        Length::Percent(_) => 0.0,
    }
}

fn blit_scaled(canvas: &mut Pixmap, image: &Pixmap, x: f32, y: f32, width: f32, height: f32) {
    let source_width = image.width();
    let source_height = image.height();
    if source_width == 0 || source_height == 0 {
        return;
    }
    let start_x = x.floor() as i32;
    let start_y = y.floor() as i32;
    let end_x = (x + width).ceil() as i32;
    let end_y = (y + height).ceil() as i32;
    let data = image.data();
    for pixel_y in start_y..end_y {
        for pixel_x in start_x..end_x {
            let sample_x = (((pixel_x as f32 + 0.5 - x) / width) * source_width as f32)
                .floor()
                .clamp(0.0, (source_width - 1) as f32) as u32;
            let sample_y = (((pixel_y as f32 + 0.5 - y) / height) * source_height as f32)
                .floor()
                .clamp(0.0, (source_height - 1) as f32) as u32;
            let offset = ((sample_y * source_width + sample_x) * 4) as usize;
            let source = [
                data[offset],
                data[offset + 1],
                data[offset + 2],
                data[offset + 3],
            ];
            blend_premultiplied_pixel(canvas, pixel_x, pixel_y, source);
        }
    }
}
