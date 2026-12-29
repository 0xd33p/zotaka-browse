use std::cell::{Cell, RefCell};

use elsa::FrozenVec;
use html5ever::tree_builder::QuirksMode;

use super::Dom;
use super::node::{Node, NodeData, NodeId};

mod sink;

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

    fn finish(self) -> Dom {
        let nodes = self
            .nodes
            .into_vec()
            .into_iter()
            .map(|node| *node)
            .collect();
        Dom::from_parts(nodes, self.document)
    }
}
