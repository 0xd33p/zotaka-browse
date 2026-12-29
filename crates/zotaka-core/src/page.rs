use zotaka_protocol::{ErrorCode, ProtocolError, SnapshotOptions};

use crate::css;
use crate::dom::{Dom, parse_html};
use crate::layout::{self, TextEngine};
use crate::refs::Refs;
use crate::snapshot;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub url: String,
    pub title: String,
    pub generation: u64,
    pub text: String,
}

pub struct Page {
    url: String,
    title: String,
    generation: u64,
    dom: Dom,
    refs: Refs,
    text_engine: Option<TextEngine>,
}

impl Default for Page {
    fn default() -> Self {
        Self::new()
    }
}

impl Page {
    pub fn new() -> Self {
        Self {
            url: String::new(),
            title: String::new(),
            generation: 0,
            dom: parse_html(""),
            refs: Refs::new(),
            text_engine: None,
        }
    }

    pub fn load(&mut self, url: &str, body: &[u8]) -> Result<(), ProtocolError> {
        let html = std::str::from_utf8(body).map_err(|error| {
            ProtocolError::new(
                ErrorCode::ParseFailed,
                format!("response body is not valid UTF-8: {error}"),
            )
        })?;
        let dom = parse_html(html);
        let title = dom.title();
        self.url = url.to_owned();
        self.title = title;
        self.generation += 1;
        self.dom = dom;
        self.refs.clear();
        Ok(())
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn snapshot(&mut self, options: &SnapshotOptions) -> Result<Snapshot, ProtocolError> {
        let styles = css::compute_styles(&self.dom);
        let engine = self.text_engine.get_or_insert_with(TextEngine::new);
        let layout_map = layout::compute_layout(&self.dom, &styles, engine);
        let tree = snapshot::render(&self.dom, options, &mut self.refs, &styles, &layout_map)?;
        let text = format!(
            "url: {}\ntitle: {}\ngeneration: {}\n{}",
            self.url, self.title, self.generation, tree
        );
        Ok(Snapshot {
            url: self.url.clone(),
            title: self.title.clone(),
            generation: self.generation,
            text,
        })
    }
}
