use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScreenshotParams {
    pub annotate: bool,
    #[serde(
        default,
        rename = "highlightRef",
        skip_serializing_if = "Option::is_none"
    )]
    pub highlight_ref: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScreenshotBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScreenshotAnnotation {
    pub number: u32,
    #[serde(rename = "ref")]
    pub reference: String,
    pub role: String,
    pub name: String,
    #[serde(rename = "box")]
    pub bounds: ScreenshotBox,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotResult {
    pub session: String,
    pub url: String,
    pub title: String,
    pub generation: u64,
    #[serde(default)]
    pub revision: u64,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub image_base64: String,
    #[serde(default)]
    pub annotations: Vec<ScreenshotAnnotation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight_box: Option<ScreenshotBox>,
}
