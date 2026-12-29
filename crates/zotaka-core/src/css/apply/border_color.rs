use super::super::color::Color;
use super::super::style::Edges;
use super::super::value::split_components;

pub(super) enum ParsedColor {
    CurrentColor,
    Value(Color),
}

impl ParsedColor {
    pub(super) fn into_edge(self) -> Option<Color> {
        match self {
            Self::CurrentColor => None,
            Self::Value(color) => Some(color),
        }
    }
}

pub(super) fn parse(raw: &str) -> Option<ParsedColor> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("currentcolor") {
        return Some(ParsedColor::CurrentColor);
    }
    Color::parse(raw).map(ParsedColor::Value)
}

pub(super) fn shorthand(value: &str) -> Option<Option<Color>> {
    split_components(value)
        .into_iter()
        .find_map(|part| parse(&part).map(ParsedColor::into_edge))
}

pub(super) fn apply_box(edges: &mut Edges<Option<Color>>, value: &str) {
    let parts = split_components(value);
    if parts.is_empty() || parts.len() > 4 {
        return;
    }
    let mut parsed = Vec::with_capacity(parts.len());
    for part in &parts {
        let Some(color) = parse(part) else {
            return;
        };
        parsed.push(color.into_edge());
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
