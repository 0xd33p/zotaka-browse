use zotaka_protocol::Incomplete;

use crate::dom::{Dom, NodeId};

const REASONS: [&str; 3] = ["canvas", "iframe", "shadow-root"];

pub(crate) fn detect(dom: &Dom) -> Option<Incomplete> {
    let mut found = [false; REASONS.len()];
    scan(dom, dom.document(), &mut found);
    let reasons: Vec<String> = REASONS
        .iter()
        .enumerate()
        .filter(|(index, _)| found[*index])
        .map(|(_, reason)| (*reason).to_owned())
        .collect();
    (!reasons.is_empty()).then_some(Incomplete { reasons })
}

fn scan(dom: &Dom, id: NodeId, found: &mut [bool; REASONS.len()]) {
    if dom.is_element(id) {
        match dom.local_name(id).as_deref() {
            Some("canvas") => found[0] = true,
            Some("iframe") => found[1] = true,
            Some("template") if dom.has_attribute(id, "shadowrootmode") => found[2] = true,
            Some("shadow-root") => found[2] = true,
            _ => {}
        }
        if dom.has_attribute(id, "shadowrootmode") {
            found[2] = true;
        }
    }
    for child in dom.children(id) {
        if dom.is_element(child) {
            scan(dom, child, found);
        }
    }
}
