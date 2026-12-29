use crate::css::ComputedStyle;
use crate::css::style::Display;
use crate::layout::{LayoutBox, TextLayout};

pub fn format_number(value: f32) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    if (rounded - rounded.round()).abs() < 0.0001 {
        return format!("{}", rounded.round() as i64);
    }
    let mut text = format!("{rounded:.2}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

pub fn box_text(value: &LayoutBox) -> String {
    format!(
        "{}x{}",
        format_number(value.width),
        format_number(value.height)
    )
}

pub fn box_full_text(value: &LayoutBox) -> String {
    format!(
        "[box={},{} {}]",
        format_number(value.x),
        format_number(value.y),
        box_text(value)
    )
}

pub fn style_text(style: &ComputedStyle) -> String {
    let mut text = format!(
        "[style=color={};font-size={}px;display={}",
        style.color,
        format_number(style.font_size),
        style.display.as_str()
    );
    if !style.background_color.is_transparent() {
        text.push_str(&format!(";background-color={}", style.background_color));
    }
    text.push(']');
    text
}

pub fn text_layout_text(layout: &TextLayout) -> String {
    let mut text = format!(
        "[lines={}] [text={}x{}]",
        layout.lines.len(),
        format_number(layout.width),
        format_number(layout.height)
    );
    if layout.lines.len() > 1 {
        let sizes: Vec<String> = layout
            .lines
            .iter()
            .map(|line| {
                format!(
                    "{}x{}",
                    format_number(line.width),
                    format_number(line.height)
                )
            })
            .collect();
        text.push_str(&format!(" [line-sizes={}]", sizes.join(";")));
    }
    text
}

pub fn is_display_none(style: Option<&ComputedStyle>) -> bool {
    style.is_some_and(|style| style.display == Display::None)
}
