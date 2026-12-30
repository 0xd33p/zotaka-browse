use zotaka_protocol::{
    ActionTarget, Incomplete, ProtocolError, ScreenshotBox, SnapshotOptions, decode_html,
};

use crate::actionability;
use crate::css::{self, StyleMap};
use crate::dom::{Dom, NodeId, parse_html};
use crate::geometry;
use crate::layout::{self, LayoutBox, LayoutMap, TextEngine};
use crate::refs::Refs;
use crate::snapshot;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub url: String,
    pub title: String,
    pub generation: u64,
    pub tree: String,
    pub text: String,
    pub truncated: bool,
    pub estimated_tokens: u64,
    pub incomplete: Option<Incomplete>,
}

struct RenderCache {
    revision: u64,
    styles: StyleMap,
    layout: LayoutMap,
}

pub struct Page {
    url: String,
    generation: u64,
    dom: Dom,
    refs: Refs,
    text_engine: Option<TextEngine>,
    render: Option<RenderCache>,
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
            generation: 0,
            dom: parse_html(""),
            refs: Refs::new(),
            text_engine: None,
            render: None,
        }
    }

    pub fn load(&mut self, url: &str, body: &[u8]) -> Result<(), ProtocolError> {
        self.load_with_ref_floor(url, body, 0)
    }

    pub fn load_with_ref_floor(
        &mut self,
        url: &str,
        body: &[u8],
        ref_floor: u64,
    ) -> Result<(), ProtocolError> {
        self.load_with_ref_floor_and_content_type(url, body, None, ref_floor)
    }

    pub fn load_with_ref_floor_and_content_type(
        &mut self,
        url: &str,
        body: &[u8],
        content_type: Option<&str>,
        ref_floor: u64,
    ) -> Result<(), ProtocolError> {
        let html = decode_html(body, content_type);
        let dom = parse_html(&html);
        self.url = url.to_owned();
        self.generation += 1;
        self.dom = dom;
        self.refs.clear();
        self.refs.reseed(ref_floor);
        self.render = None;
        Ok(())
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn set_url(&mut self, url: &str) {
        self.url = url.to_owned();
    }

    pub fn title(&self) -> String {
        self.dom.title()
    }

    pub fn dom(&self) -> &Dom {
        &self.dom
    }

    pub fn dom_mut(&mut self) -> &mut Dom {
        &mut self.dom
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn refs_next(&self) -> u64 {
        self.refs.next()
    }

    pub fn resolve_ref(&self, reference: &str) -> Result<NodeId, ProtocolError> {
        actionability::resolve_ref(&self.dom, &self.refs, reference, self.generation)
    }

    pub fn describe_node(&self, id: NodeId) -> Option<ActionTarget> {
        snapshot::describe_node(&self.dom, id)
    }

    pub fn describe_ref(&self, reference: &str) -> Option<ActionTarget> {
        let node = self.resolve_ref(reference).ok()?;
        self.describe_node(node)
    }

    pub fn ref_box(&mut self, reference: &str) -> Option<ScreenshotBox> {
        let node = self.resolve_ref(reference).ok()?;
        self.ensure_render();
        let cache = self.render.as_ref()?;
        let box_ = cache.layout.boxes.get(&node)?;
        (box_.width > 0.0 && box_.height > 0.0).then_some(ScreenshotBox {
            x: box_.x,
            y: box_.y,
            width: box_.width,
            height: box_.height,
        })
    }

    pub fn effective_disabled(&self, id: NodeId) -> bool {
        actionability::effective_disabled(&self.dom, id)
    }

    pub fn covering_element(&mut self, id: NodeId) -> Option<NodeId> {
        self.ensure_render();
        let cache = self.render.as_ref()?;
        actionability::covering_element(&self.dom, &cache.styles, &cache.layout, id)
    }

    pub fn layout_box(&mut self, id: NodeId) -> Option<LayoutBox> {
        self.ensure_render();
        self.render
            .as_ref()
            .and_then(|cache| cache.layout.boxes.get(&id).copied())
    }

    pub fn computed_style_properties(&mut self, id: NodeId) -> Option<Vec<(String, String)>> {
        self.ensure_render();
        let cache = self.render.as_ref()?;
        let style = cache.styles.get(&id)?;
        let layout_box = cache.layout.boxes.get(&id).copied();
        Some(geometry::style_properties(style, layout_box))
    }

    pub fn read_markdown(&mut self) -> String {
        self.ensure_render();
        let cache = self.render.as_ref().expect("render cache");
        crate::read::markdown(&self.dom, &cache.styles)
    }

    pub fn read_text(&mut self) -> String {
        self.ensure_render();
        let cache = self.render.as_ref().expect("render cache");
        crate::read::visible_text(&self.dom, &cache.styles)
    }

    pub fn select_visible(&mut self, selector: &str) -> Result<bool, String> {
        self.ensure_render();
        let matches = self.dom.query_selector_all(self.dom.document(), selector)?;
        let cache = self.render.as_ref().expect("render cache");
        Ok(matches.into_iter().any(|id| {
            !crate::read::is_hidden(&self.dom, &cache.styles, id)
                && cache
                    .layout
                    .boxes
                    .get(&id)
                    .is_some_and(|layout| layout.width > 0.0 && layout.height > 0.0)
        }))
    }

    pub fn visible_text_contains(&mut self, needle: &str) -> bool {
        let target = needle.split_whitespace().collect::<Vec<_>>().join(" ");
        if target.is_empty() {
            return false;
        }
        let text = self.read_text();
        let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
        collapsed.contains(&target)
    }

    pub fn screenshot(
        &mut self,
        annotate: bool,
        highlight_ref: Option<&str>,
        fetch_image: &mut dyn FnMut(&str) -> Result<Vec<u8>, String>,
    ) -> Result<crate::RenderOutput, ProtocolError> {
        let highlight_box = highlight_ref.and_then(|reference| self.ref_box(reference));
        self.ensure_render();
        let Page {
            url,
            dom,
            refs,
            text_engine,
            render,
            ..
        } = self;
        let cache = render.as_ref().expect("render cache");
        let engine = text_engine.get_or_insert_with(TextEngine::new);
        let mut rendered = crate::render::render_page(
            dom,
            &cache.styles,
            &cache.layout,
            refs,
            engine,
            url.as_str(),
            annotate,
            fetch_image,
        )?;
        rendered.highlight_box = highlight_box;
        Ok(rendered)
    }

    pub fn snapshot(&mut self, options: &SnapshotOptions) -> Result<Snapshot, ProtocolError> {
        self.ensure_render();
        let cache = self.render.as_ref().expect("render cache");
        let incomplete = snapshot::detect_incomplete(&self.dom);
        let lines = snapshot::collect(
            &self.dom,
            options,
            &mut self.refs,
            &cache.styles,
            &cache.layout,
        )?;
        let title = self.dom.title();
        let mut header = format!(
            "url: {}\ntitle: {}\ngeneration: {}",
            self.url, title, self.generation
        );
        if let Some(info) = &incomplete {
            header.push_str(&format!(
                "\nwarning: snapshot incomplete: {}",
                info.reasons.join(", ")
            ));
        }
        let budgeted = snapshot::apply_budget(lines, &header, options.max_tokens);
        let text = if budgeted.tree.is_empty() {
            header
        } else {
            format!("{header}\n{}", budgeted.tree)
        };
        Ok(Snapshot {
            url: self.url.clone(),
            title,
            generation: self.generation,
            tree: budgeted.tree,
            text,
            truncated: budgeted.truncated,
            estimated_tokens: budgeted.estimated_tokens,
            incomplete,
        })
    }

    fn ensure_render(&mut self) {
        let revision = self.dom.revision();
        if self
            .render
            .as_ref()
            .is_some_and(|cache| cache.revision == revision)
        {
            return;
        }
        let styles = css::compute_styles(&self.dom);
        let engine = self.text_engine.get_or_insert_with(TextEngine::new);
        let layout = layout::compute_layout(&self.dom, &styles, engine);
        self.render = Some(RenderCache {
            revision,
            styles,
            layout,
        });
    }
}
