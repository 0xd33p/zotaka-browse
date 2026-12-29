use std::borrow::Cow;
use std::cell::{Cell, RefCell};

use elsa::FrozenVec;
use html5ever::tendril::StrTendril;
use html5ever::tree_builder::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::{Attribute, ExpandedName, QualName};

use super::Dom;
use super::node::{Node, NodeData, NodeId};

pub(crate) struct DomArena {
    nodes: FrozenVec<Box<Node>>,
    document: NodeId,
    quirks: Cell<QuirksMode>,
    errors: RefCell<Vec<String>>,
}

impl DomArena {
    pub(crate) fn new() -> Self {
        let nodes = FrozenVec::new();
        nodes.push(Box::new(Node::new(NodeData::Document)));
        Self {
            nodes,
            document: NodeId(0),
            quirks: Cell::new(QuirksMode::NoQuirks),
            errors: RefCell::new(Vec::new()),
        }
    }

    fn node(&self, id: NodeId) -> &Node {
        self.nodes.get(id.0).expect("node id out of bounds")
    }

    fn alloc(&self, data: NodeData) -> NodeId {
        self.nodes.push(Box::new(Node::new(data)));
        NodeId(self.nodes.len() - 1)
    }

    fn detach(&self, child: NodeId) {
        if let Some(parent) = self.node(child).parent.take() {
            self.node(parent)
                .children
                .borrow_mut()
                .retain(|candidate| *candidate != child);
        }
    }

    fn attach(&self, parent: NodeId, child: NodeId) {
        self.detach(child);
        self.node(parent).children.borrow_mut().push(child);
        self.node(child).parent.set(Some(parent));
    }

    fn append_text_to_existing(&self, id: NodeId, text: &str) -> bool {
        match &self.node(id).data {
            NodeData::Text(existing) => {
                existing.borrow_mut().push_str(text);
                true
            }
            _ => false,
        }
    }
}

impl TreeSink for DomArena {
    type Handle = NodeId;
    type Output = Dom;
    type ElemName<'a>
        = ExpandedName<'a>
    where
        Self: 'a;

    fn finish(self) -> Self::Output {
        let nodes = self
            .nodes
            .into_vec()
            .into_iter()
            .map(|node| *node)
            .collect();
        Dom::from_parts(nodes, self.document)
    }

    fn parse_error(&self, msg: Cow<'static, str>) {
        self.errors.borrow_mut().push(msg.into_owned());
    }

    fn get_document(&self) -> Self::Handle {
        self.document
    }

    fn elem_name<'a>(&'a self, target: &'a Self::Handle) -> Self::ElemName<'a> {
        match &self.node(*target).data {
            NodeData::Element { name, .. } => name.expanded(),
            _ => panic!("elem_name called on a non-element node"),
        }
    }

    fn create_element(
        &self,
        name: QualName,
        attrs: Vec<Attribute>,
        flags: ElementFlags,
    ) -> Self::Handle {
        let attrs = attrs
            .into_iter()
            .map(|attr| (attr.name.local.to_string(), attr.value.to_string()))
            .collect();
        let template_contents = if flags.template {
            Some(self.alloc(NodeData::Fragment))
        } else {
            None
        };
        self.alloc(NodeData::Element {
            name,
            attrs: RefCell::new(attrs),
            template_contents: Cell::new(template_contents),
            mathml_annotation_xml_integration_point: flags.mathml_annotation_xml_integration_point,
        })
    }

    fn create_comment(&self, text: StrTendril) -> Self::Handle {
        self.alloc(NodeData::Comment(text.to_string()))
    }

    fn create_pi(&self, target: StrTendril, data: StrTendril) -> Self::Handle {
        self.alloc(NodeData::ProcessingInstruction {
            target: target.to_string(),
            data: data.to_string(),
        })
    }

    fn append(&self, parent: &Self::Handle, child: NodeOrText<Self::Handle>) {
        match child {
            NodeOrText::AppendText(text) => {
                if text.is_empty() {
                    return;
                }
                let last = self.node(*parent).children.borrow().last().copied();
                if let Some(last) = last
                    && self.append_text_to_existing(last, text.as_ref())
                {
                    return;
                }
                let id = self.alloc(NodeData::Text(RefCell::new(text.to_string())));
                self.attach(*parent, id);
            }
            NodeOrText::AppendNode(node) => self.attach(*parent, node),
        }
    }

    fn append_before_sibling(&self, sibling: &Self::Handle, child: NodeOrText<Self::Handle>) {
        let Some(parent) = self.node(*sibling).parent.get() else {
            return;
        };
        match child {
            NodeOrText::AppendText(text) => {
                if text.is_empty() {
                    return;
                }
                let index = self
                    .node(parent)
                    .children
                    .borrow()
                    .iter()
                    .position(|candidate| *candidate == *sibling);
                let Some(index) = index else {
                    return;
                };
                if index > 0 {
                    let previous = self.node(parent).children.borrow()[index - 1];
                    if self.append_text_to_existing(previous, text.as_ref()) {
                        return;
                    }
                }
                let id = self.alloc(NodeData::Text(RefCell::new(text.to_string())));
                let mut children = self.node(parent).children.borrow_mut();
                let position = index.min(children.len());
                children.insert(position, id);
                drop(children);
                self.node(id).parent.set(Some(parent));
            }
            NodeOrText::AppendNode(node) => {
                self.detach(node);
                let mut children = self.node(parent).children.borrow_mut();
                let position = children
                    .iter()
                    .position(|candidate| *candidate == *sibling)
                    .unwrap_or(children.len());
                children.insert(position, node);
                drop(children);
                self.node(node).parent.set(Some(parent));
            }
        }
    }

    fn append_based_on_parent_node(
        &self,
        element: &Self::Handle,
        prev_element: &Self::Handle,
        child: NodeOrText<Self::Handle>,
    ) {
        if self.node(*element).parent.get().is_some() {
            self.append_before_sibling(element, child);
        } else {
            self.append(prev_element, child);
        }
    }

    fn append_doctype_to_document(
        &self,
        name: StrTendril,
        _public_id: StrTendril,
        _system_id: StrTendril,
    ) {
        let id = self.alloc(NodeData::Doctype {
            name: name.to_string(),
        });
        self.attach(self.document, id);
    }

    fn get_template_contents(&self, target: &Self::Handle) -> Self::Handle {
        match &self.node(*target).data {
            NodeData::Element {
                template_contents, ..
            } => template_contents.get().unwrap_or(self.document),
            _ => self.document,
        }
    }

    fn same_node(&self, x: &Self::Handle, y: &Self::Handle) -> bool {
        x == y
    }

    fn set_quirks_mode(&self, mode: QuirksMode) {
        self.quirks.set(mode);
    }

    fn add_attrs_if_missing(&self, target: &Self::Handle, attrs: Vec<Attribute>) {
        let NodeData::Element {
            attrs: existing, ..
        } = &self.node(*target).data
        else {
            return;
        };
        let mut existing = existing.borrow_mut();
        for attr in attrs {
            let name = attr.name.local.to_string();
            if existing.iter().any(|(key, _)| *key == name) {
                continue;
            }
            existing.push((name, attr.value.to_string()));
        }
    }

    fn remove_from_parent(&self, target: &Self::Handle) {
        self.detach(*target);
    }

    fn reparent_children(&self, node: &Self::Handle, new_parent: &Self::Handle) {
        let children = std::mem::take(&mut *self.node(*node).children.borrow_mut());
        for child in children {
            self.node(child).parent.set(Some(*new_parent));
            self.node(*new_parent).children.borrow_mut().push(child);
        }
    }

    fn is_mathml_annotation_xml_integration_point(&self, target: &Self::Handle) -> bool {
        match &self.node(*target).data {
            NodeData::Element {
                mathml_annotation_xml_integration_point,
                ..
            } => *mathml_annotation_xml_integration_point,
            _ => false,
        }
    }
}
