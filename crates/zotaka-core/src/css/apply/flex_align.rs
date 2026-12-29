use super::super::color::Color;
use super::super::style::{Align, ComputedStyle};
use super::super::value::{Context, Length, SizeValue, split_components};

pub(super) fn parse_color(value: &str, current: Color) -> Option<Color> {
    if value.eq_ignore_ascii_case("currentcolor") {
        return Some(current);
    }
    Color::parse(value)
}

pub(super) fn parse_number(value: &str) -> Option<f32> {
    let number = value.trim().parse::<f32>().ok()?;
    number.is_finite().then_some(number)
}

pub(super) fn parse_align(value: &str) -> Option<Align> {
    Some(match value.trim().to_ascii_lowercase().as_str() {
        "normal" => Align::Normal,
        "start" | "flex-start" => Align::Start,
        "end" | "flex-end" => Align::End,
        "center" => Align::Center,
        "space-between" => Align::SpaceBetween,
        "space-around" => Align::SpaceAround,
        "space-evenly" => Align::SpaceEvenly,
        "stretch" => Align::Stretch,
        "baseline" => Align::Baseline,
        _ => return None,
    })
}

pub(super) fn apply_flex(style: &mut ComputedStyle, value: &str, lengths: &Context) {
    let lower = value.to_ascii_lowercase();
    if lower == "none" {
        style.flex_grow = 0.0;
        style.flex_shrink = 0.0;
        style.flex_basis = SizeValue::Auto;
        return;
    }
    if lower == "auto" {
        style.flex_grow = 1.0;
        style.flex_shrink = 1.0;
        style.flex_basis = SizeValue::Auto;
        return;
    }
    let parts = split_components(value);
    match parts.len() {
        1 => {
            if let Some(number) = parse_number(&parts[0]) {
                style.flex_grow = number;
                style.flex_shrink = 1.0;
                style.flex_basis = SizeValue::Length(Length::Percent(0.0));
            } else if let Some(basis) = lengths.resolve_size(&parts[0]) {
                style.flex_basis = basis;
            }
        }
        2 => {
            if let Some(number) = parse_number(&parts[0]) {
                style.flex_grow = number;
            }
            if let Some(number) = parse_number(&parts[1]) {
                style.flex_shrink = number;
            } else if let Some(basis) = lengths.resolve_size(&parts[1]) {
                style.flex_basis = basis;
            }
        }
        _ => {
            if let Some(number) = parse_number(&parts[0]) {
                style.flex_grow = number;
            }
            if let Some(number) = parse_number(&parts[1]) {
                style.flex_shrink = number;
            }
            if let Some(basis) = lengths.resolve_size(&parts[2]) {
                style.flex_basis = basis;
            }
        }
    }
}

pub(super) fn apply_gap(style: &mut ComputedStyle, value: &str, lengths: &Context) {
    let parts: Vec<String> = split_components(value);
    if let Some(row) = parts.first().and_then(|part| lengths.resolve_length(part)) {
        style.row_gap = row;
    }
    if let Some(column) = parts
        .get(1)
        .or(parts.first())
        .and_then(|part| lengths.resolve_length(part))
    {
        style.column_gap = column;
    }
}
