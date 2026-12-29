use serde::Deserialize;
use zotaka_protocol::SessionEvent;

pub const MAX_TIMELINE_ROWS: usize = 500;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DaemonStatus {
    #[serde(default)]
    pub sessions: Vec<SessionSummary>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct SessionSummary {
    #[serde(rename = "session")]
    pub id: String,
    #[serde(default)]
    pub worker_pid: Option<u32>,
    #[serde(default)]
    pub start: Option<String>,
    #[serde(default)]
    pub tabs: Option<u32>,
    #[serde(default)]
    pub generation: Option<u64>,
    #[serde(default)]
    pub revision: Option<u64>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
}

impl SessionSummary {
    pub fn url(&self) -> &str {
        self.url.as_deref().unwrap_or_default()
    }

    pub fn title(&self) -> &str {
        self.title.as_deref().unwrap_or_default()
    }

    pub fn display_title(&self) -> &str {
        let title = self.title();
        if title.is_empty() { "untitled" } else { title }
    }

    pub fn generation(&self) -> u64 {
        self.generation.unwrap_or(0)
    }

    pub fn revision(&self) -> u64 {
        self.revision.unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineRow {
    pub revision: u64,
    pub op: String,
    pub reference: Option<String>,
    pub role: String,
    pub name: String,
    pub url: String,
    pub ok: bool,
    pub status: String,
    pub error: Option<String>,
    pub duration_ms: u64,
}

impl TimelineRow {
    pub fn from_event(event: &SessionEvent) -> Option<Self> {
        match event {
            SessionEvent::Action {
                revision,
                op,
                reference,
                role,
                name,
                url,
                ok,
                status,
                error,
                duration_ms,
                ..
            } => Some(Self {
                revision: *revision,
                op: op.clone(),
                reference: reference.clone(),
                role: role.clone(),
                name: name.clone(),
                url: url.clone(),
                ok: *ok,
                status: status.clone(),
                error: error.clone(),
                duration_ms: *duration_ms,
            }),
            _ => None,
        }
    }

    pub fn target_label(&self) -> String {
        match (self.role.is_empty(), self.name.is_empty()) {
            (true, true) => self.reference.clone().unwrap_or_default(),
            (false, true) => self.role.clone(),
            (true, false) => format!("\"{}\"", self.name),
            (false, false) => format!("{} \"{}\"", self.role, self.name),
        }
    }

    pub fn status_label(&self) -> &str {
        if !self.status.is_empty() {
            return &self.status;
        }
        if self.ok { "ok" } else { "error" }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Timeline {
    pub rows: Vec<TimelineRow>,
    pub highlight_ref: Option<String>,
}

impl Timeline {
    pub fn reset(&mut self) {
        self.rows.clear();
        self.highlight_ref = None;
    }

    pub fn apply_events(&mut self, events: &[SessionEvent]) {
        for event in events {
            let Some(row) = TimelineRow::from_event(event) else {
                continue;
            };
            self.highlight_ref = if row.ok { row.reference.clone() } else { None };
            self.rows.push(row);
            if self.rows.len() > MAX_TIMELINE_ROWS {
                let overflow = self.rows.len() - MAX_TIMELINE_ROWS;
                self.rows.drain(..overflow);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum WatchStatus {
    #[default]
    Idle,
    Connecting,
    Live,
    Error(String),
}

#[derive(Debug, Clone, Default)]
pub struct WatchView {
    pub session: Option<String>,
    pub status: WatchStatus,
    pub url: String,
    pub title: String,
    pub generation: u64,
    pub revision: u64,
    pub timeline: Timeline,
    pub message: Option<String>,
    pub frame_revision: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl RectF {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

pub fn fit_rect(
    container_width: f32,
    container_height: f32,
    image_width: u32,
    image_height: u32,
) -> RectF {
    let image_width = image_width.max(1) as f32;
    let image_height = image_height.max(1) as f32;
    let scale =
        (container_width.max(0.0) / image_width).min(container_height.max(0.0) / image_height);
    let width = image_width * scale;
    let height = image_height * scale;
    RectF::new(
        (container_width - width) / 2.0,
        (container_height - height) / 2.0,
        width,
        height,
    )
}

pub fn map_box(
    placement: RectF,
    image_width: u32,
    image_height: u32,
    bounds: zotaka_protocol::ScreenshotBox,
) -> RectF {
    let scale_x = placement.width / image_width.max(1) as f32;
    let scale_y = placement.height / image_height.max(1) as f32;
    RectF::new(
        placement.x + bounds.x * scale_x,
        placement.y + bounds.y * scale_y,
        bounds.width * scale_x,
        bounds.height * scale_y,
    )
}
