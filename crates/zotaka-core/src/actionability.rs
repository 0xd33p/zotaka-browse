use zotaka_protocol::{ErrorCode, ProtocolError};

use crate::css::StyleMap;
use crate::css::style::Position;
use crate::dom::{Dom, NodeId};
use crate::layout::LayoutMap;
use crate::refs::Refs;

const FORM_CONTROLS: &[&str] = &[
    "button", "input", "select", "textarea", "option", "optgroup", "fieldset",
];

pub(crate) fn resolve_ref(
    dom: &Dom,
    refs: &Refs,
    reference: &str,
    generation: u64,
) -> Result<NodeId, ProtocolError> {
    let Some(digits) = reference.strip_prefix('e') else {
        return Err(ProtocolError::new(
            ErrorCode::MalformedRequest,
            format!("invalid ref {reference:?}: expected e<number>"),
        ));
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(ProtocolError::new(
            ErrorCode::MalformedRequest,
            format!("invalid ref {reference:?}: expected e<number>"),
        ));
    }
    let Ok(number) = digits.parse::<u64>() else {
        return Err(stale_ref(reference, generation));
    };
    let Some(node) = refs.node_for(number) else {
        return Err(stale_ref(reference, generation));
    };
    if !dom.has_node(node) || !dom.is_element(node) || !dom.is_connected(node) {
        return Err(stale_ref(reference, generation));
    }
    Ok(node)
}

fn stale_ref(reference: &str, generation: u64) -> ProtocolError {
    ProtocolError::new(
        ErrorCode::StaleRef,
        format!("ref {reference} is not live in generation {generation}"),
    )
    .generation(generation)
}

pub(crate) fn effective_disabled(dom: &Dom, id: NodeId) -> bool {
    let mut current = Some(id);
    while let Some(node) = current {
        if dom.is_element(node) {
            let local = dom.local_name(node).unwrap_or_default();
            if FORM_CONTROLS.contains(&local.as_str()) && dom.has_attribute(node, "disabled") {
                let exempt = local == "fieldset" && inside_first_legend(dom, id, node);
                if !exempt {
                    return true;
                }
            }
            if dom
                .attribute(node, "aria-disabled")
                .is_some_and(|value| value.trim().eq_ignore_ascii_case("true"))
            {
                return true;
            }
        }
        current = dom.parent(node);
    }
    false
}

fn inside_first_legend(dom: &Dom, target: NodeId, fieldset: NodeId) -> bool {
    let Some(legend) = dom.children(fieldset).into_iter().find(|child| {
        dom.is_element(*child) && dom.local_name(*child).as_deref() == Some("legend")
    }) else {
        return false;
    };
    dom.is_ancestor_of(legend, target)
}

pub(crate) fn covering_element(
    dom: &Dom,
    styles: &StyleMap,
    layout: &LayoutMap,
    target: NodeId,
) -> Option<NodeId> {
    let target_box = layout.boxes.get(&target)?;
    if target_box.width <= 0.0 || target_box.height <= 0.0 {
        return None;
    }
    let point_x = target_box.x + target_box.width / 2.0;
    let point_y = target_box.y + target_box.height / 2.0;
    let mut elements = Vec::new();
    collect_elements(dom, dom.document(), &mut elements);
    let mut topmost: Option<(u8, usize, NodeId)> = None;
    for (index, candidate) in elements.into_iter().enumerate() {
        if candidate == target {
            continue;
        }
        if dom.is_ancestor_of(candidate, target) || dom.is_ancestor_of(target, candidate) {
            continue;
        }
        let Some(box_) = layout.boxes.get(&candidate) else {
            continue;
        };
        if box_.width <= 0.0 || box_.height <= 0.0 {
            continue;
        }
        let contains = point_x >= box_.x
            && point_x <= box_.x + box_.width
            && point_y >= box_.y
            && point_y <= box_.y + box_.height;
        if !contains {
            continue;
        }
        let positioned = u8::from(
            styles
                .get(&candidate)
                .is_some_and(|style| style.position != Position::Static),
        );
        if topmost.is_none_or(|(rank, order, _)| (positioned, index) > (rank, order)) {
            topmost = Some((positioned, index, candidate));
        }
    }
    topmost.map(|(_, _, id)| id)
}

fn collect_elements(dom: &Dom, node: NodeId, output: &mut Vec<NodeId>) {
    if dom.is_element(node) {
        output.push(node);
    }
    for child in dom.children(node) {
        if dom.is_element(child) {
            collect_elements(dom, child, output);
        }
    }
}
