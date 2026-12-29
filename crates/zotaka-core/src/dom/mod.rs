use std::cell::Cell;

mod arena;
mod mutate;
mod node;
mod parse;
mod query;
mod scripts;
mod serialize;

pub use node::NodeId;
pub(crate) use node::{Node, NodeData};
pub use parse::parse_html;
pub use scripts::ScriptElement;

pub struct Dom {
    nodes: Vec<Node>,
    document: NodeId,
    revision: Cell<u64>,
}

impl Dom {
    pub(crate) fn from_parts(nodes: Vec<Node>, document: NodeId) -> Self {
        Self {
            nodes,
            document,
            revision: Cell::new(0),
        }
    }

    pub fn document(&self) -> NodeId {
        self.document
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision.get()
    }

    pub(crate) fn touch(&self) {
        self.revision.set(self.revision.get().wrapping_add(1));
    }

    pub(crate) fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0]
    }

    pub(crate) fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id.0]
    }

    pub(crate) fn alloc(&mut self, node: Node) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(node);
        id
    }

    pub fn children(&self, id: NodeId) -> Vec<NodeId> {
        self.node(id).children.borrow().clone()
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.node(id).parent.get()
    }

    pub fn is_element(&self, id: NodeId) -> bool {
        matches!(self.node(id).data, NodeData::Element { .. })
    }

    pub fn has_node(&self, id: NodeId) -> bool {
        id.0 < self.nodes.len()
    }

    pub fn is_connected(&self, id: NodeId) -> bool {
        if !self.has_node(id) {
            return false;
        }
        let mut current = Some(id);
        while let Some(node) = current {
            if node == self.document {
                return true;
            }
            current = self.parent(node);
        }
        false
    }

    pub fn is_ancestor_of(&self, ancestor: NodeId, node: NodeId) -> bool {
        let mut current = Some(node);
        while let Some(id) = current {
            if id == ancestor {
                return true;
            }
            current = self.parent(id);
        }
        false
    }

    pub fn node_type(&self, id: NodeId) -> u8 {
        match &self.node(id).data {
            NodeData::Element { .. } => 1,
            NodeData::Text(_) => 3,
            NodeData::ProcessingInstruction { .. } => 7,
            NodeData::Comment(_) => 8,
            NodeData::Document => 9,
            NodeData::Doctype { .. } => 10,
            NodeData::Fragment => 11,
        }
    }

    pub fn local_name(&self, id: NodeId) -> Option<String> {
        match &self.node(id).data {
            NodeData::Element { name, .. } => Some(name.local.to_string()),
            _ => None,
        }
    }

    pub fn attribute(&self, id: NodeId, name: &str) -> Option<String> {
        match &self.node(id).data {
            NodeData::Element { attrs, .. } => attrs
                .borrow()
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone()),
            _ => None,
        }
    }

    pub fn has_attribute(&self, id: NodeId, name: &str) -> bool {
        match &self.node(id).data {
            NodeData::Element { attrs, .. } => attrs.borrow().iter().any(|(key, _)| key == name),
            _ => false,
        }
    }

    pub fn text_of(&self, id: NodeId) -> Option<String> {
        match &self.node(id).data {
            NodeData::Text(text) => Some(text.borrow().clone()),
            _ => None,
        }
    }

    pub fn text_content(&self, id: NodeId) -> String {
        let mut output = String::new();
        self.collect_text(id, &mut output);
        output
    }

    pub(crate) fn raw_text(&self, id: NodeId) -> String {
        let mut output = String::new();
        self.collect_raw_text(id, &mut output);
        output
    }

    fn collect_raw_text(&self, id: NodeId, output: &mut String) {
        match &self.node(id).data {
            NodeData::Text(text) => output.push_str(&text.borrow()),
            NodeData::Element { .. } | NodeData::Document | NodeData::Fragment => {
                for child in self.children(id) {
                    self.collect_raw_text(child, output);
                }
            }
            NodeData::Doctype { .. }
            | NodeData::Comment(_)
            | NodeData::ProcessingInstruction { .. } => {}
        }
    }

    fn collect_text(&self, id: NodeId, output: &mut String) {
        match &self.node(id).data {
            NodeData::Text(text) => output.push_str(&text.borrow()),
            NodeData::Element { name, .. } => {
                let local = name.local.as_ref();
                if matches!(local, "script" | "style" | "template" | "noscript") {
                    return;
                }
                for child in self.children(id) {
                    self.collect_text(child, output);
                }
            }
            NodeData::Document | NodeData::Fragment => {
                for child in self.children(id) {
                    self.collect_text(child, output);
                }
            }
            NodeData::Doctype { .. }
            | NodeData::Comment(_)
            | NodeData::ProcessingInstruction { .. } => {}
        }
    }

    pub fn title(&self) -> String {
        self.find_element("title")
            .map(|id| collapse_whitespace(&self.text_content(id)))
            .unwrap_or_default()
    }

    pub fn find_element(&self, local: &str) -> Option<NodeId> {
        self.find_in(self.document, &|dom, id| {
            dom.local_name(id).as_deref() == Some(local)
        })
    }

    pub fn find_by_id(&self, value: &str) -> Option<NodeId> {
        self.find_in(self.document, &|dom, id| {
            dom.is_element(id) && dom.attribute(id, "id").as_deref() == Some(value)
        })
    }

    pub fn find_label_for(&self, target_id: &str) -> Option<NodeId> {
        self.find_in(self.document, &|dom, id| {
            dom.local_name(id).as_deref() == Some("label")
                && dom.attribute(id, "for").as_deref() == Some(target_id)
        })
    }

    fn find_in(&self, id: NodeId, predicate: &dyn Fn(&Dom, NodeId) -> bool) -> Option<NodeId> {
        if predicate(self, id) {
            return Some(id);
        }
        for child in self.children(id) {
            if let Some(found) = self.find_in(child, predicate) {
                return Some(found);
            }
        }
        None
    }
}

pub(crate) fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
