use crate::css::ComputedStyle;
use crate::css::StyleMap;
use crate::css::style::Display;
use crate::dom::{Dom, NodeId};

mod inline;
mod markdown;
mod text;

const SKIP_TAGS: &[&str] = &[
    "script", "style", "template", "noscript", "head", "title", "meta", "link", "base",
];

pub(crate) use markdown::markdown;
pub(crate) use text::visible_text;

pub(super) fn local(dom: &Dom, id: NodeId) -> Option<String> {
    dom.local_name(id)
}

pub(super) fn is_skipped(dom: &Dom, id: NodeId) -> bool {
    local(dom, id).is_some_and(|tag| SKIP_TAGS.contains(&tag.as_str()))
}

pub(crate) fn is_hidden(dom: &Dom, styles: &StyleMap, id: NodeId) -> bool {
    dom.has_attribute(id, "hidden") || styles.get(&id).is_some_and(is_none)
}

fn is_none(style: &ComputedStyle) -> bool {
    style.display == Display::None
}

pub(super) fn visible_children(dom: &Dom, styles: &StyleMap, id: NodeId) -> Vec<NodeId> {
    dom.children(id)
        .into_iter()
        .filter(|child| {
            if dom.is_element(*child) {
                !is_skipped(dom, *child) && !is_hidden(dom, styles, *child)
            } else {
                dom.text_of(*child).is_some()
            }
        })
        .collect()
}

pub(super) fn is_block_tag(tag: &str) -> bool {
    matches!(
        tag,
        "html"
            | "body"
            | "address"
            | "article"
            | "aside"
            | "blockquote"
            | "details"
            | "dd"
            | "div"
            | "dl"
            | "dt"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hgroup"
            | "hr"
            | "li"
            | "main"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "summary"
            | "table"
            | "tbody"
            | "td"
            | "tfoot"
            | "th"
            | "thead"
            | "tr"
            | "ul"
    )
}

pub(super) fn raw_text(dom: &Dom, id: NodeId) -> String {
    let mut output = String::new();
    collect_raw(dom, id, &mut output);
    output
}

fn collect_raw(dom: &Dom, id: NodeId, output: &mut String) {
    if let Some(text) = dom.text_of(id) {
        output.push_str(&text);
        return;
    }
    if dom.is_element(id) && is_skipped(dom, id) {
        return;
    }
    for child in dom.children(id) {
        if dom.is_element(child) {
            let tag = local(dom, child).unwrap_or_default();
            if tag == "br" {
                output.push('\n');
                continue;
            }
        }
        collect_raw(dom, child, output);
    }
}

pub(super) fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
