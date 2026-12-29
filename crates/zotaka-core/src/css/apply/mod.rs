mod box_model;
mod flex_align;

use super::color::Color;
use super::style::{
    BoxSizing, ComputedStyle, Display, FlexDirection, FlexWrap, LineHeight, Position,
};
use super::value::{Context, split_components};

use box_model::{
    apply_border, apply_box, apply_size, assign_edge, border_width, parse_border_value,
    parse_margin_value, parse_padding_value,
};

fn border_color_component(raw: &str) -> Option<Option<Color>> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("currentcolor") {
        return Some(None);
    }
    Color::parse(raw).map(Some)
}

fn border_color_of(value: &str) -> Option<Option<Color>> {
    for part in split_components(value) {
        let Some(color) = border_color_component(&part) else {
            continue;
        };
        return Some(color);
    }
    None
}

fn apply_color_box(edges: &mut super::style::Edges<Option<Color>>, value: &str) {
    let parts = split_components(value);
    if parts.is_empty() || parts.len() > 4 {
        return;
    }
    let mut parsed = Vec::with_capacity(parts.len());
    for part in &parts {
        let Some(color) = border_color_component(part) else {
            return;
        };
        parsed.push(color);
    }
    let (top, right, bottom, left) = match parsed.len() {
        1 => (parsed[0], parsed[0], parsed[0], parsed[0]),
        2 => (parsed[0], parsed[1], parsed[0], parsed[1]),
        3 => (parsed[0], parsed[1], parsed[2], parsed[1]),
        _ => (parsed[0], parsed[1], parsed[2], parsed[3]),
    };
    edges.top = top;
    edges.right = right;
    edges.bottom = bottom;
    edges.left = left;
}
use flex_align::{apply_flex, apply_gap, parse_align, parse_color, parse_number};

pub struct ApplyContext {
    pub font_size: f32,
    pub root_font_size: f32,
    pub viewport_width: f32,
    pub viewport_height: f32,
}

impl ApplyContext {
    fn lengths(&self) -> Context {
        Context {
            font_size: self.font_size,
            root_font_size: self.root_font_size,
            viewport_width: self.viewport_width,
            viewport_height: self.viewport_height,
        }
    }
}

pub fn font_size_from_raw(
    raw: &str,
    parent_font_size: f32,
    root_font_size: f32,
    viewport_width: f32,
    viewport_height: f32,
) -> Option<f32> {
    let context = Context {
        font_size: parent_font_size,
        root_font_size,
        viewport_width,
        viewport_height,
    };
    match raw.trim().to_ascii_lowercase().as_str() {
        "small" => Some(13.0),
        "medium" => Some(16.0),
        "large" => Some(18.0),
        "x-large" => Some(24.0),
        "xx-large" => Some(32.0),
        "smaller" => Some(parent_font_size / 1.2),
        "larger" => Some(parent_font_size * 1.2),
        _ => context.resolve_font_size(raw),
    }
}

pub fn apply_property(style: &mut ComputedStyle, name: &str, value: &str, context: &ApplyContext) {
    let value = value.trim();
    let lengths = context.lengths();
    match name {
        "display" => match value.to_ascii_lowercase().as_str() {
            "block" | "flow-root" | "list-item" => style.display = Display::Block,
            "inline" => style.display = Display::Inline,
            "inline-block" => style.display = Display::InlineBlock,
            "flex" | "inline-flex" => style.display = Display::Flex,
            "grid" | "inline-grid" => style.display = Display::Grid,
            "none" => style.display = Display::None,
            _ => {}
        },
        "color" => {
            let Some(color) = parse_color(value, style.color) else {
                return;
            };
            style.color = color;
        }
        "background-color" => {
            let Some(color) = Color::parse(value) else {
                return;
            };
            style.background_color = color;
        }
        "background" => {
            for part in split_components(value) {
                if let Some(color) = Color::parse(&part) {
                    style.background_color = color;
                    break;
                }
            }
        }
        "font-weight" => match value.to_ascii_lowercase().as_str() {
            "normal" => style.font_weight = 400,
            "bold" => style.font_weight = 700,
            "bolder" => style.font_weight = 700,
            "lighter" => style.font_weight = 300,
            other => {
                let Ok(number) = other.parse::<f32>() else {
                    return;
                };
                style.font_weight = number.clamp(1.0, 1000.0) as u16;
            }
        },
        "font-family" => style.font_family = value.to_owned(),
        "line-height" => {
            if value.eq_ignore_ascii_case("normal") {
                style.line_height = LineHeight::Normal;
            } else if let Ok(number) = value.parse::<f32>() {
                if number > 0.0 {
                    style.line_height = LineHeight::Number(number);
                }
            } else {
                let Some(length) = lengths.resolve_length(value) else {
                    return;
                };
                style.line_height = LineHeight::Px(length.resolve(style.font_size));
            }
        }
        "box-sizing" => match value.to_ascii_lowercase().as_str() {
            "border-box" => style.box_sizing = BoxSizing::BorderBox,
            "content-box" => style.box_sizing = BoxSizing::ContentBox,
            _ => {}
        },
        "position" => match value.to_ascii_lowercase().as_str() {
            "static" => style.position = Position::Static,
            "relative" | "sticky" => style.position = Position::Relative,
            "absolute" => style.position = Position::Absolute,
            "fixed" => style.position = Position::Fixed,
            _ => {}
        },
        "width" => {
            apply_size(&mut style.width, value, &lengths);
        }
        "height" => {
            apply_size(&mut style.height, value, &lengths);
        }
        "min-width" => {
            apply_size(&mut style.min_width, value, &lengths);
        }
        "max-width" => {
            apply_size(&mut style.max_width, value, &lengths);
        }
        "min-height" => {
            apply_size(&mut style.min_height, value, &lengths);
        }
        "max-height" => {
            apply_size(&mut style.max_height, value, &lengths);
        }
        "margin" => {
            apply_box(&mut style.margin, value, &lengths, parse_margin_value);
        }
        "margin-top" | "margin-right" | "margin-bottom" | "margin-left" => {
            let Some(parsed) = parse_margin_value(value, &lengths) else {
                return;
            };
            assign_edge(&mut style.margin, name, parsed);
        }
        "padding" => {
            apply_box(&mut style.padding, value, &lengths, parse_padding_value);
        }
        "padding-top" | "padding-right" | "padding-bottom" | "padding-left" => {
            let Some(parsed) = parse_padding_value(value, &lengths) else {
                return;
            };
            assign_edge(&mut style.padding, name, parsed);
        }
        "border" => {
            apply_border(&mut style.border, value, &lengths);
            if let Some(color) = border_color_of(value) {
                style.border_color = super::style::Edges::all(color);
            }
        }
        "border-top" | "border-right" | "border-bottom" | "border-left" => {
            let Some(width) = border_width(value, &lengths) else {
                return;
            };
            assign_edge(&mut style.border, name, width);
            if let Some(color) = border_color_of(value) {
                assign_edge(&mut style.border_color, name, color);
            }
        }
        "border-width" => {
            apply_box(&mut style.border, value, &lengths, parse_border_value);
        }
        "border-color" => {
            apply_color_box(&mut style.border_color, value);
        }
        "border-top-color" | "border-right-color" | "border-bottom-color" | "border-left-color" => {
            let Some(color) = border_color_component(value) else {
                return;
            };
            match name {
                "border-top-color" => style.border_color.top = color,
                "border-right-color" => style.border_color.right = color,
                "border-bottom-color" => style.border_color.bottom = color,
                _ => style.border_color.left = color,
            }
        }
        "flex-direction" => match value.to_ascii_lowercase().as_str() {
            "row" => style.flex_direction = FlexDirection::Row,
            "row-reverse" => style.flex_direction = FlexDirection::RowReverse,
            "column" => style.flex_direction = FlexDirection::Column,
            "column-reverse" => style.flex_direction = FlexDirection::ColumnReverse,
            _ => {}
        },
        "flex-wrap" => match value.to_ascii_lowercase().as_str() {
            "nowrap" => style.flex_wrap = FlexWrap::NoWrap,
            "wrap" => style.flex_wrap = FlexWrap::Wrap,
            "wrap-reverse" => style.flex_wrap = FlexWrap::WrapReverse,
            _ => {}
        },
        "justify-content" => {
            let Some(align) = parse_align(value) else {
                return;
            };
            style.justify_content = align;
        }
        "align-items" => {
            let Some(align) = parse_align(value) else {
                return;
            };
            style.align_items = align;
        }
        "flex" => apply_flex(style, value, &lengths),
        "flex-grow" => {
            let Some(number) = parse_number(value) else {
                return;
            };
            style.flex_grow = number;
        }
        "flex-shrink" => {
            let Some(number) = parse_number(value) else {
                return;
            };
            style.flex_shrink = number;
        }
        "flex-basis" => {
            apply_size(&mut style.flex_basis, value, &lengths);
        }
        "gap" => apply_gap(style, value, &lengths),
        "row-gap" => {
            let Some(length) = lengths.resolve_length(value) else {
                return;
            };
            style.row_gap = length;
        }
        "column-gap" => {
            let Some(length) = lengths.resolve_length(value) else {
                return;
            };
            style.column_gap = length;
        }
        "grid-template-columns" => style.grid_template_columns = value.to_owned(),
        "grid-template-rows" => style.grid_template_rows = value.to_owned(),
        "grid-column" => style.grid_column = value.to_owned(),
        "grid-row" => style.grid_row = value.to_owned(),
        _ => {}
    }
}
