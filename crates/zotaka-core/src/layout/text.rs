use std::borrow::Cow;
use std::sync::Arc;

use parley::fontique::{Blob, Collection, CollectionOptions, GenericFamily, SourceCache};
use parley::style::FontFamily;
use parley::{FontContext, FontWeight, LayoutContext, LineHeight, StyleProperty};

use crate::css::ComputedStyle;
use crate::css::LineHeight as CssLineHeight;

pub(crate) static FONT_DATA: &[u8] = include_bytes!("../../assets/fonts/DejaVuSans.ttf");

#[derive(Clone, Debug, PartialEq)]
pub struct LineBox {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextLayout {
    pub width: f32,
    pub height: f32,
    pub lines: Vec<LineBox>,
}

pub struct TextEngine {
    font_cx: FontContext,
    layout_cx: LayoutContext<[u8; 4]>,
}

impl TextEngine {
    pub fn new() -> Self {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        collection.register_fonts(Blob::new(Arc::new(FONT_DATA)), None);
        if let Some(family) = collection.family_id("DejaVu Sans") {
            for generic in [
                GenericFamily::SansSerif,
                GenericFamily::Serif,
                GenericFamily::Monospace,
                GenericFamily::Cursive,
                GenericFamily::Fantasy,
                GenericFamily::SystemUi,
            ] {
                collection.set_generic_families(generic, std::iter::once(family));
            }
        }
        Self {
            font_cx: FontContext {
                collection,
                source_cache: SourceCache::default(),
            },
            layout_cx: LayoutContext::new(),
        }
    }

    pub(crate) fn layout_glyphs(
        &mut self,
        text: &str,
        style: &ComputedStyle,
        max_width: Option<f32>,
    ) -> parley::Layout<[u8; 4]> {
        let mut builder = self
            .layout_cx
            .ranged_builder(&mut self.font_cx, text, 1.0, true);
        let family = if style.font_family.trim().is_empty() {
            "DejaVu Sans".to_owned()
        } else {
            style.font_family.clone()
        };
        builder.push_default(StyleProperty::FontFamily(FontFamily::Source(Cow::Owned(
            family,
        ))));
        builder.push_default(StyleProperty::FontSize(style.font_size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(f32::from(
            style.font_weight,
        ))));
        let line_height = match style.line_height {
            CssLineHeight::Normal => LineHeight::MetricsRelative(1.0),
            CssLineHeight::Number(factor) => LineHeight::FontSizeRelative(factor),
            CssLineHeight::Px(value) => LineHeight::Absolute(value),
        };
        builder.push_default(StyleProperty::LineHeight(line_height));
        let mut layout = builder.build(text);
        layout.break_all_lines(max_width);
        layout
    }

    pub fn layout(
        &mut self,
        text: &str,
        style: &ComputedStyle,
        max_width: Option<f32>,
    ) -> TextLayout {
        if text.is_empty() {
            return TextLayout {
                width: 0.0,
                height: 0.0,
                lines: Vec::new(),
            };
        }
        let layout = self.layout_glyphs(text, style, max_width);
        let lines = layout
            .lines()
            .map(|line| {
                let metrics = line.metrics();
                LineBox {
                    width: metrics.advance,
                    height: metrics.line_height,
                }
            })
            .collect();
        TextLayout {
            width: layout.width(),
            height: layout.height(),
            lines,
        }
    }
}

impl Default for TextEngine {
    fn default() -> Self {
        Self::new()
    }
}
