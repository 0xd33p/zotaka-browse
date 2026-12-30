mod budget;
mod format;
mod incomplete;
pub(crate) mod lines;
pub(crate) mod roles;
mod tree;

pub(crate) use budget::apply as apply_budget;
pub(crate) use format::format_number;
pub(crate) use incomplete::detect as detect_incomplete;
pub(crate) use tree::{collect, compact_name};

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
