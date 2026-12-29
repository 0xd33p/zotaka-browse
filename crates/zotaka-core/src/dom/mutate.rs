use html5ever::{LocalName, QualName, ns};

use super::node::{Node, NodeData};
use super::{Dom, NodeId};
use crate::dom::parse::parse_html;

impl Dom {
    pub fn create_element(&mut self, local: &str) -> Option<NodeId> {
        let local = local.trim().to_ascii_lowercase();
        if local.is_empty() {
            return None;
        }
        self.touch();
        let name = QualName::new(None, ns!(html), LocalName::from(local.as_str()));
        Some(self.alloc(Node::new(NodeData::Element {
            name,
            attrs: std::cell::RefCell::new(Vec::new()),
            template_contents: std::cell::Cell::new(None),
            mathml_annotation_xml_integration_point: false,
        })))
    }

    pub fn create_text(&mut self, text: &str) -> NodeId {
        self.touch();
        self.alloc(Node::new(NodeData::Text(std::cell::RefCell::new(
            text.to_owned(),
        ))))
    }

    pub fn create_comment(&mut self, text: &str) -> NodeId {
        self.touch();
        self.alloc(Node::new(NodeData::Comment(text.to_owned())))
    }

    pub fn append_child(&mut self, parent: NodeId, child: NodeId) -> bool {
        if parent == child || self.is_ancestor(child, parent) {
            return false;
        }
        if !self.is_element(parent) && parent != self.document() {
            return false;
        }
        self.touch();
        self.detach(child);
        self.node_mut(parent).children.borrow_mut().push(child);
        self.node_mut(child).parent.set(Some(parent));
        true
    }

    pub fn remove_child(&mut self, parent: NodeId, child: NodeId) -> bool {
        if self.parent(child) != Some(parent) {
            return false;
        }
        self.detach(child);
        true
    }

    pub fn detach(&mut self, child: NodeId) {
        if let Some(parent) = self.node_mut(child).parent.take() {
            self.touch();
            self.node_mut(parent)
                .children
                .borrow_mut()
                .retain(|candidate| *candidate != child);
        }
    }

    pub fn set_text_content(&mut self, id: NodeId, text: &str) {
        self.touch();
        match &self.node(id).data {
            NodeData::Text(existing) => {
                existing.borrow_mut().clear();
                existing.borrow_mut().push_str(text);
            }
            NodeData::Element { .. } | NodeData::Fragment => {
                self.clear_children(id);
                if !text.is_empty() {
                    let child = self.create_text(text);
                    self.append_child(id, child);
                }
            }
            _ => {}
        }
    }

    pub fn set_attribute(&mut self, id: NodeId, name: &str, value: &str) {
        if !matches!(self.node(id).data, NodeData::Element { .. }) {
            return;
        }
        self.touch();
        let NodeData::Element { attrs, .. } = &self.node(id).data else {
            return;
        };
        let mut attrs = attrs.borrow_mut();
        if let Some(existing) = attrs.iter_mut().find(|(key, _)| key == name) {
            existing.1 = value.to_owned();
        } else {
            attrs.push((name.to_owned(), value.to_owned()));
        }
    }

    pub fn remove_attribute(&mut self, id: NodeId, name: &str) {
        if !matches!(self.node(id).data, NodeData::Element { .. }) {
            return;
        }
        self.touch();
        let NodeData::Element { attrs, .. } = &self.node(id).data else {
            return;
        };
        attrs.borrow_mut().retain(|(key, _)| key != name);
    }

    pub fn clear_children(&mut self, parent: NodeId) {
        self.touch();
        let children = std::mem::take(&mut *self.node_mut(parent).children.borrow_mut());
        for child in children {
            self.node_mut(child).parent.set(None);
        }
    }

    pub fn set_inner_html(&mut self, id: NodeId, html: &str) {
        self.touch();
        self.clear_children(id);
        let wrapper = format!("<body>{html}</body>");
        let fragment = parse_html(&wrapper);
        let Some(source_body) = fragment.find_element("body") else {
            return;
        };
        self.clone_children_from(id, &fragment, source_body);
    }

    pub fn set_document_title(&mut self, title: &str) {
        self.touch();
        if let Some(existing) = self.find_element("title") {
            self.set_text_content(existing, title);
            return;
        }
        let Some(title_node) = self.create_element("title") else {
            return;
        };
        let text = self.create_text(title);
        self.append_child(title_node, text);
        let head = match self.find_element("head") {
            Some(head) => head,
            None => {
                let Some(head) = self.create_element("head") else {
                    return;
                };
                self.append_child(self.document, head);
                head
            }
        };
        self.append_child(head, title_node);
    }

    fn clone_children_from(&mut self, dest_parent: NodeId, source: &Dom, source_parent: NodeId) {
        for child in source.children(source_parent) {
            self.clone_node_from(dest_parent, source, child);
        }
    }

    fn clone_node_from(&mut self, dest_parent: NodeId, source: &Dom, source_id: NodeId) {
        match &source.node(source_id).data {
            NodeData::Element { name, attrs, .. } => {
                let Some(element) = self.create_element(name.local.as_ref()) else {
                    return;
                };
                let values = attrs.borrow().clone();
                for (key, value) in values {
                    self.set_attribute(element, &key, &value);
                }
                self.append_child(dest_parent, element);
                self.clone_children_from(element, source, source_id);
            }
            NodeData::Text(text) => {
                let text = text.borrow().clone();
                let node = self.create_text(&text);
                self.append_child(dest_parent, node);
            }
            NodeData::Comment(text) => {
                let node = self.create_comment(text);
                self.append_child(dest_parent, node);
            }
            NodeData::Fragment => self.clone_children_from(dest_parent, source, source_id),
            NodeData::Document => {}
            NodeData::Doctype { .. } | NodeData::ProcessingInstruction { .. } => {}
        }
    }

    fn is_ancestor(&self, ancestor: NodeId, node: NodeId) -> bool {
        let mut current = Some(node);
        while let Some(id) = current {
            if id == ancestor {
                return true;
            }
            current = self.parent(id);
        }
        false
    }
}
