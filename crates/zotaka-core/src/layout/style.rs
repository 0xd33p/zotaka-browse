use std::str::FromStr;

use taffy::geometry::{Line, Rect, Size};
use taffy::style::{
    AlignContent, AlignItems, Dimension, Display, FlexDirection, FlexWrap, GridPlacement,
    GridTemplateComponent, GridTemplateRepetition, LengthPercentage, LengthPercentageAuto,
    Position, RepetitionCount, Style, TrackSizingFunction,
};
use taffy::style_helpers::{FromLength, FromPercent, TaffyAuto};

use crate::css::style::{
    Align, BoxSizing, ComputedStyle, Display as CssDisplay, FlexDirection as CssFlexDirection,
    FlexWrap as CssFlexWrap, Position as CssPosition,
};
use crate::css::value::{Length, LengthAuto, SizeValue, split_components};

pub fn taffy_style(style: &ComputedStyle) -> Style {
    let mut result = Style::DEFAULT;
    result.display = match style.display {
        CssDisplay::Block | CssDisplay::Inline | CssDisplay::InlineBlock => Display::Block,
        CssDisplay::Flex => Display::Flex,
        CssDisplay::Grid => Display::Grid,
        CssDisplay::None => Display::None,
    };
    result.box_sizing = match style.box_sizing {
        BoxSizing::BorderBox => taffy::style::BoxSizing::BorderBox,
        BoxSizing::ContentBox => taffy::style::BoxSizing::ContentBox,
    };
    result.position = match style.position {
        CssPosition::Static => Position::Static,
        CssPosition::Relative => Position::Relative,
        CssPosition::Absolute => Position::Absolute,
        CssPosition::Fixed => Position::Fixed,
    };
    result.size = Size {
        width: dimension(style.width),
        height: dimension(style.height),
    };
    result.min_size = Size {
        width: length_auto(style.min_width),
        height: length_auto(style.min_height),
    };
    result.max_size = Size {
        width: length_auto(style.max_width),
        height: length_auto(style.max_height),
    };
    result.margin = Rect {
        left: margin(style.margin.left),
        right: margin(style.margin.right),
        top: margin(style.margin.top),
        bottom: margin(style.margin.bottom),
    };
    result.padding = Rect {
        left: length(style.padding.left),
        right: length(style.padding.right),
        top: length(style.padding.top),
        bottom: length(style.padding.bottom),
    };
    result.border = Rect {
        left: LengthPercentage::length(style.border.left),
        right: LengthPercentage::length(style.border.right),
        top: LengthPercentage::length(style.border.top),
        bottom: LengthPercentage::length(style.border.bottom),
    };
    result.flex_direction = match style.flex_direction {
        CssFlexDirection::Row => FlexDirection::Row,
        CssFlexDirection::RowReverse => FlexDirection::RowReverse,
        CssFlexDirection::Column => FlexDirection::Column,
        CssFlexDirection::ColumnReverse => FlexDirection::ColumnReverse,
    };
    result.flex_wrap = match style.flex_wrap {
        CssFlexWrap::NoWrap => FlexWrap::NoWrap,
        CssFlexWrap::Wrap => FlexWrap::Wrap,
        CssFlexWrap::WrapReverse => FlexWrap::WrapReverse,
    };
    result.flex_grow = style.flex_grow;
    result.flex_shrink = style.flex_shrink;
    result.flex_basis = dimension(style.flex_basis);
    result.justify_content = align_content(style.justify_content);
    result.align_items = align_items(style.align_items);
    result.gap = Size {
        width: length(style.column_gap),
        height: length(style.row_gap),
    };
    result.grid_template_columns = parse_tracks(&style.grid_template_columns);
    result.grid_template_rows = parse_tracks(&style.grid_template_rows);
    result.grid_column = parse_grid_line(&style.grid_column);
    result.grid_row = parse_grid_line(&style.grid_row);
    result
}

pub fn text_leaf_style() -> Style {
    let mut result = Style::DEFAULT;
    result.display = Display::Block;
    result.size = Size {
        width: Dimension::AUTO,
        height: Dimension::AUTO,
    };
    result.min_size = Size::auto();
    result.max_size = Size::auto();
    result.margin = Rect::zero();
    result.padding = Rect::zero();
    result.border = Rect::zero();
    result
}

fn dimension(value: SizeValue) -> Dimension {
    match value {
        SizeValue::Auto => Dimension::AUTO,
        SizeValue::Length(Length::Px(px)) => Dimension::from_length(px),
        SizeValue::Length(Length::Percent(percent)) => Dimension::from_percent(percent / 100.0),
    }
}

fn length_auto(value: SizeValue) -> LengthPercentageAuto {
    match value {
        SizeValue::Auto => LengthPercentageAuto::AUTO,
        SizeValue::Length(Length::Px(px)) => LengthPercentageAuto::from_length(px),
        SizeValue::Length(Length::Percent(percent)) => {
            LengthPercentageAuto::from_percent(percent / 100.0)
        }
    }
}

fn margin(value: LengthAuto) -> LengthPercentageAuto {
    match value {
        LengthAuto::Auto => LengthPercentageAuto::AUTO,
        LengthAuto::Length(length_value) => match length_value {
            Length::Px(px) => LengthPercentageAuto::from_length(px),
            Length::Percent(percent) => LengthPercentageAuto::from_percent(percent / 100.0),
        },
    }
}

fn length(value: Length) -> LengthPercentage {
    match value {
        Length::Px(px) => LengthPercentage::from_length(px),
        Length::Percent(percent) => LengthPercentage::from_percent(percent / 100.0),
    }
}

fn align_items(value: Align) -> AlignItems {
    match value {
        Align::Normal => AlignItems::NORMAL,
        Align::Start | Align::SpaceBetween | Align::SpaceAround | Align::SpaceEvenly => {
            AlignItems::START
        }
        Align::End => AlignItems::END,
        Align::Center => AlignItems::CENTER,
        Align::Stretch => AlignItems::STRETCH,
        Align::Baseline => AlignItems::BASELINE,
    }
}

fn align_content(value: Align) -> AlignContent {
    match value {
        Align::Normal => AlignContent::NORMAL,
        Align::Start => AlignContent::START,
        Align::End => AlignContent::END,
        Align::Center => AlignContent::CENTER,
        Align::SpaceBetween => AlignContent::SPACE_BETWEEN,
        Align::SpaceAround => AlignContent::SPACE_AROUND,
        Align::SpaceEvenly => AlignContent::SPACE_EVENLY,
        Align::Stretch => AlignContent::STRETCH,
        Align::Baseline => AlignContent::START,
    }
}

fn parse_tracks(raw: &str) -> Vec<GridTemplateComponent<String>> {
    let mut tracks = Vec::new();
    for part in split_components(raw) {
        if let Some(inner) = part
            .strip_prefix("repeat(")
            .or_else(|| part.strip_prefix("repeat( "))
            .and_then(|value| value.strip_suffix(')'))
        {
            if let Some(template) = parse_repeat(inner) {
                tracks.push(template);
            }
            continue;
        }
        if let Ok(track) = TrackSizingFunction::from_str(&part) {
            tracks.push(GridTemplateComponent::Single(track));
        }
    }
    tracks
}

fn parse_repeat(inner: &str) -> Option<GridTemplateComponent<String>> {
    let (count_raw, tracks_raw) = inner.split_once(',')?;
    let count = match count_raw.trim().to_ascii_lowercase().as_str() {
        "auto-fill" => RepetitionCount::AutoFill,
        "auto-fit" => RepetitionCount::AutoFit,
        other => RepetitionCount::Count(other.parse::<u16>().ok()?),
    };
    let mut tracks = Vec::new();
    for part in split_components(tracks_raw) {
        if let Ok(track) = TrackSizingFunction::from_str(&part) {
            tracks.push(track);
        }
    }
    if tracks.is_empty() {
        return None;
    }
    Some(GridTemplateComponent::Repeat(GridTemplateRepetition {
        count,
        tracks,
        line_names: Vec::new(),
    }))
}

fn parse_grid_line(raw: &str) -> Line<GridPlacement<String>> {
    let parts: Vec<&str> = raw
        .split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return Line {
            start: GridPlacement::Auto,
            end: GridPlacement::Auto,
        };
    }
    let start = GridPlacement::from_str(parts[0]).unwrap_or(GridPlacement::Auto);
    let end = parts
        .get(1)
        .and_then(|part| GridPlacement::from_str(part).ok())
        .unwrap_or(GridPlacement::Auto);
    Line { start, end }
}
