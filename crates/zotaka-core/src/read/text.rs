use super::{is_block_tag, is_hidden, is_skipped, local, raw_text, tidy};
use crate::css::StyleMap;
use crate::dom::{Dom, NodeId};

pub(crate) fn visible_text(dom: &Dom, styles: &StyleMap) -> String {
    let start = dom.find_element("body").unwrap_or_else(|| dom.document());
    let mut raw = String::new();
    collect_visible(dom, styles, start, &mut raw);
    let lines: Vec<String> = raw
        .lines()
        .map(tidy)
        .filter(|line| !line.is_empty())
        .collect();
    lines.join("\n")
}

fn collect_visible(dom: &Dom, styles: &StyleMap, id: NodeId, output: &mut String) {
    if let Some(text) = dom.text_of(id) {
        output.push_str(&text);
        return;
    }
    if !dom.is_element(id) {
        for child in dom.children(id) {
            collect_visible(dom, styles, child, output);
        }
        return;
    }
    if is_skipped(dom, id) || is_hidden(dom, styles, id) {
        return;
    }
    let tag = local(dom, id).unwrap_or_default();
    if tag == "br" {
        output.push('\n');
        return;
    }
    if tag == "pre" {
        output.push('\n');
        output.push_str(&raw_text(dom, id));
        output.push('\n');
        return;
    }
    let block = is_block_tag(&tag);
    if block {
        output.push('\n');
    }
    for child in dom.children(id) {
        collect_visible(dom, styles, child, output);
    }
    if block {
        output.push('\n');
    }
}
