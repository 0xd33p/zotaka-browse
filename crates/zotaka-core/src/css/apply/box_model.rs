use super::super::style::Edges;
use super::super::value::{Context, Length, LengthAuto, SizeValue, split_components};

pub(super) fn apply_size(target: &mut SizeValue, value: &str, lengths: &Context) {
    if let Some(parsed) = lengths.resolve_size(value) {
        *target = parsed;
    }
}

pub(super) fn parse_margin_value(value: &str, lengths: &Context) -> Option<LengthAuto> {
    lengths.resolve_length_auto(value)
}

pub(super) fn parse_padding_value(value: &str, lengths: &Context) -> Option<Length> {
    lengths.resolve_length(value)
}

pub(super) fn parse_border_value(value: &str, lengths: &Context) -> Option<f32> {
    let length = lengths.resolve_length(value)?;
    match length {
        Length::Px(px) => Some(px.max(0.0)),
        Length::Percent(_) => None,
    }
}

pub(super) fn apply_box<T: Copy, F: Fn(&str, &Context) -> Option<T>>(
    edges: &mut Edges<T>,
    value: &str,
    lengths: &Context,
    context: F,
) {
    let parts = split_components(value);
    if parts.is_empty() || parts.len() > 4 {
        return;
    }
    let mut parsed = Vec::with_capacity(parts.len());
    for part in &parts {
        let Some(value) = context(part, lengths) else {
            return;
        };
        parsed.push(value);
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

pub(super) fn assign_edge<T>(edges: &mut Edges<T>, name: &str, value: T) {
    match name.rsplit('-').next() {
        Some("top") => edges.top = value,
        Some("right") => edges.right = value,
        Some("bottom") => edges.bottom = value,
        Some("left") => edges.left = value,
        _ => {}
    }
}

pub(super) fn border_width(value: &str, lengths: &Context) -> Option<f32> {
    for part in split_components(value) {
        let lower = part.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "none" | "hidden" | "solid" | "dashed" | "dotted" | "double"
        ) {
            if matches!(lower.as_str(), "none" | "hidden") {
                return Some(0.0);
            }
            continue;
        }
        if let Some(width) = parse_border_value(&part, lengths) {
            return Some(width);
        }
    }
    Some(1.0)
}

pub(super) fn apply_border(edges: &mut Edges<f32>, value: &str, lengths: &Context) {
    if let Some(width) = border_width(value, lengths) {
        *edges = Edges::all(width);
    }
}
