use std::collections::HashMap;

use zotaka_protocol::{ErrorCode, ProtocolError, SnapshotOptions};

use super::roles::{self, RoleInfo, RoleKind};
use crate::dom::{Dom, NodeId, collapse_whitespace};

const NAME_LIMIT: usize = 120;

pub(crate) fn render_tree(
    dom: &Dom,
    options: &SnapshotOptions,
    refs: &mut HashMap<NodeId, u64>,
    next_ref: &mut u64,
) -> Result<String, ProtocolError> {
    let start = resolve_start(dom, options, refs)?;
    let mut renderer = Renderer {
        dom,
        options,
        refs,
        next_ref,
        lines: Vec::new(),
    };
    renderer.walk_node(start, 0);
    Ok(renderer.lines.join("\n"))
}

fn resolve_start(
    dom: &Dom,
    options: &SnapshotOptions,
    refs: &HashMap<NodeId, u64>,
) -> Result<NodeId, ProtocolError> {
    let Some(scope) = options.scope.as_deref() else {
        return Ok(dom.find_element("body").unwrap_or_else(|| dom.document()));
    };
    let number = scope
        .strip_prefix('e')
        .and_then(|digits| digits.parse::<u64>().ok());
    let found = number.and_then(|number| {
        refs.iter()
            .find_map(|(node, value)| (*value == number).then_some(*node))
    });
    found.ok_or_else(|| {
        ProtocolError::new(
            ErrorCode::NotFound,
            format!("unknown snapshot scope: {scope}"),
        )
    })
}

struct Renderer<'a> {
    dom: &'a Dom,
    options: &'a SnapshotOptions,
    refs: &'a mut HashMap<NodeId, u64>,
    next_ref: &'a mut u64,
    lines: Vec<String>,
}

impl Renderer<'_> {
    fn walk_node(&mut self, id: NodeId, depth: u32) {
        if !self.dom.is_element(id) {
            return;
        }
        if let Some(limit) = self.options.depth
            && depth > limit
        {
            return;
        }
        let info = roles::classify(self.dom, id);
        match info.kind {
            RoleKind::Skip => {}
            RoleKind::Transparent => self.walk_children(id, depth, false),
            RoleKind::Label => self.walk_children(id, depth, true),
            RoleKind::Leaf => self.emit_element(id, depth, &info, false),
            RoleKind::TextContainer => {
                if roles::has_semantic_children(self.dom, id) {
                    self.emit_element(id, depth, &info, false);
                    self.walk_children(id, depth + 1, false);
                } else {
                    self.emit_element(id, depth, &info, true);
                }
            }
            RoleKind::Container => {
                self.emit_element(id, depth, &info, false);
                self.walk_children(id, depth + 1, false);
            }
        }
    }

    fn walk_children(&mut self, parent: NodeId, depth: u32, suppress_text: bool) {
        if let Some(limit) = self.options.depth
            && depth > limit
        {
            return;
        }
        for child in self.dom.children(parent) {
            if let Some(text) = self.dom.text_of(child) {
                if !suppress_text {
                    self.emit_text(&text, depth);
                }
            } else if self.dom.is_element(child) {
                self.walk_node(child, depth);
            }
        }
    }

    fn emit_element(&mut self, id: NodeId, depth: u32, info: &RoleInfo, text_leaf: bool) {
        let interactive = roles::is_interactive(info.role);
        if !self.options.interactive && interactive {
            return;
        }
        if !self.options.visible && !interactive && !matches!(info.kind, RoleKind::Container) {
            return;
        }
        let raw_name = roles::accessible_name(self.dom, id, info.role);
        let name = self.normalize(&raw_name);
        if text_leaf && name.is_empty() {
            return;
        }
        let reference = self.ref_for(id);
        let mut line = String::new();
        line.push_str(&"  ".repeat(depth as usize));
        line.push_str("- ");
        line.push_str(info.role);
        if !name.is_empty() {
            line.push_str(" \"");
            line.push_str(&escape_name(&name));
            line.push('"');
        }
        if let Some(level) = info.level {
            line.push_str(&format!(" [level={level}]"));
        }
        line.push_str(&format!(" [ref=e{reference}]"));
        self.lines.push(line);
    }

    fn emit_text(&mut self, text: &str, depth: u32) {
        if !self.options.visible {
            return;
        }
        let normalized = self.normalize(text);
        if normalized.is_empty() {
            return;
        }
        self.lines.push(format!(
            "{}- text \"{}\"",
            "  ".repeat(depth as usize),
            escape_name(&normalized)
        ));
    }

    fn normalize(&self, text: &str) -> String {
        let collapsed = collapse_whitespace(text);
        if !self.options.compact || collapsed.chars().count() <= NAME_LIMIT {
            return collapsed;
        }
        let truncated: String = collapsed.chars().take(NAME_LIMIT - 3).collect();
        format!("{truncated}...")
    }

    fn ref_for(&mut self, id: NodeId) -> u64 {
        if let Some(existing) = self.refs.get(&id) {
            return *existing;
        }
        *self.next_ref += 1;
        let number = *self.next_ref;
        self.refs.insert(id, number);
        number
    }
}

fn escape_name(name: &str) -> String {
    let mut escaped = String::with_capacity(name.len());
    for character in name.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            other => escaped.push(other),
        }
    }
    escaped
}
