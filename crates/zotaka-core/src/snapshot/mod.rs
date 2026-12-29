mod format;
pub(crate) mod roles;
mod tree;

pub(crate) use format::format_number;
pub(crate) use tree::{compact_name, render_tree as render};

use zotaka_protocol::ActionTarget;

use crate::dom::{Dom, NodeId};

pub fn describe_node(dom: &Dom, id: NodeId) -> Option<ActionTarget> {
    if !dom.is_element(id) {
        return None;
    }
    let info = roles::classify(dom, id);
    if info.role.is_empty() {
        return None;
    }
    let name = compact_name(&roles::accessible_name(dom, id, info.role));
    Some(ActionTarget {
        role: info.role.to_owned(),
        name,
    })
}
