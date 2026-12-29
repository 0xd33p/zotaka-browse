use std::cell::{Cell, RefCell};

use html5ever::QualName;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub usize);

#[derive(Debug)]
pub(crate) struct Node {
    pub(crate) data: NodeData,
    pub(crate) parent: Cell<Option<NodeId>>,
    pub(crate) children: RefCell<Vec<NodeId>>,
}

impl Node {
    pub(crate) fn new(data: NodeData) -> Self {
        Self {
            data,
            parent: Cell::new(None),
            children: RefCell::new(Vec::new()),
        }
    }
}

#[derive(Debug)]
#[allow(dead_code)]
pub(crate) enum NodeData {
    Document,
    Fragment,
    Doctype {
        name: String,
    },
    Element {
        name: QualName,
        attrs: RefCell<Vec<(String, String)>>,
        template_contents: Cell<Option<NodeId>>,
        mathml_annotation_xml_integration_point: bool,
    },
    Text(RefCell<String>),
    Comment(String),
    ProcessingInstruction {
        target: String,
        data: String,
    },
}
