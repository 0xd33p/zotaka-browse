mod roles;
mod tree;

use std::collections::HashMap;

use zotaka_protocol::{ProtocolError, SnapshotOptions};

use crate::dom::{Dom, NodeId};

pub(crate) fn render(
    dom: &Dom,
    options: &SnapshotOptions,
    refs: &mut HashMap<NodeId, u64>,
    next_ref: &mut u64,
) -> Result<String, ProtocolError> {
    tree::render_tree(dom, options, refs, next_ref)
}
