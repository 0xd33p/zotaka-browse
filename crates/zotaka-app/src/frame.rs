use std::sync::{Mutex, MutexGuard};

use base64::Engine as _;
use tiny_skia::Pixmap;
use zotaka_protocol::{ScreenshotBox, ScreenshotResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl FrameImage {
    pub fn from_png(bytes: &[u8]) -> Result<Self, String> {
        let pixmap =
            Pixmap::decode_png(bytes).map_err(|error| format!("invalid PNG frame: {error}"))?;
        Ok(Self {
            width: pixmap.width(),
            height: pixmap.height(),
            rgba: pixmap.data().to_vec(),
        })
    }

    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let offset = ((y * self.width + x) * 4) as usize;
        let data = &self.rgba;
        Some([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ])
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameUpdate {
    pub session: String,
    pub revision: u64,
    pub image: FrameImage,
    pub highlight: Option<ScreenshotBox>,
}

pub fn decode_screenshot(result: &ScreenshotResult) -> Result<FrameUpdate, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(result.image_base64.as_bytes())
        .map_err(|error| format!("invalid base64 screenshot: {error}"))?;
    let image = FrameImage::from_png(&bytes)?;
    Ok(FrameUpdate {
        session: result.session.clone(),
        revision: result.revision,
        image,
        highlight: result.highlight_box,
    })
}

#[derive(Default)]
pub struct FrameSlot {
    latest: Mutex<Option<FrameUpdate>>,
}

impl FrameSlot {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn publish(&self, frame: FrameUpdate) {
        *lock(&self.latest) = Some(frame);
    }

    pub fn take(&self) -> Option<FrameUpdate> {
        lock(&self.latest).take()
    }

    pub fn clear(&self) {
        lock(&self.latest).take();
    }

    pub fn has_frame(&self) -> bool {
        lock(&self.latest).is_some()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
