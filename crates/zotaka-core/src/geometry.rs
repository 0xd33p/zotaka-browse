use crate::css::ComputedStyle;
use crate::css::style::LineHeight;
use crate::layout::LayoutBox;
use crate::snapshot::format_number;

pub(crate) fn style_properties(
    style: &ComputedStyle,
    layout_box: Option<LayoutBox>,
) -> Vec<(String, String)> {
    let line_height = match style.line_height {
        LineHeight::Normal => "normal".to_owned(),
        LineHeight::Number(value) => format_number(value),
        LineHeight::Px(value) => px(value),
    };
    let (width, height) = match layout_box {
        Some(box_) => (px(box_.width), px(box_.height)),
        None => ("auto".to_owned(), "auto".to_owned()),
    };
    vec![
        ("display".to_owned(), style.display.as_str().to_owned()),
        ("position".to_owned(), style.position.as_str().to_owned()),
        ("color".to_owned(), style.color.to_css()),
        (
            "background-color".to_owned(),
            style.background_color.to_css(),
        ),
        ("font-size".to_owned(), px(style.font_size)),
        ("font-weight".to_owned(), style.font_weight.to_string()),
        ("font-family".to_owned(), style.font_family.clone()),
        ("line-height".to_owned(), line_height),
        (
            "box-sizing".to_owned(),
            style.box_sizing.as_str().to_owned(),
        ),
        ("width".to_owned(), width),
        ("height".to_owned(), height),
    ]
}

fn px(value: f32) -> String {
    format!("{}px", format_number(value))
}
