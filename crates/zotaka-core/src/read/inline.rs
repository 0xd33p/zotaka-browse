use super::{is_hidden, is_skipped, local, raw_text, tidy};
use crate::css::StyleMap;
use crate::dom::{Dom, NodeId};

pub(super) fn inline_text(dom: &Dom, styles: &StyleMap, id: NodeId) -> String {
    let mut output = String::new();
    for child in dom.children(id) {
        if let Some(text) = dom.text_of(child) {
            output.push_str(&text);
            continue;
        }
        if !dom.is_element(child) {
            continue;
        }
        if is_skipped(dom, child) || is_hidden(dom, styles, child) {
            continue;
        }
        output.push_str(&inline_element(dom, styles, child));
    }
    output
}

pub(super) fn inline_element(dom: &Dom, styles: &StyleMap, id: NodeId) -> String {
    if is_skipped(dom, id) || is_hidden(dom, styles, id) {
        return String::new();
    }
    let tag = local(dom, id).unwrap_or_default();
    match tag.as_str() {
        "br" => " ".to_owned(),
        "img" => {
            let alt = dom.attribute(id, "alt").unwrap_or_default();
            let src = dom.attribute(id, "src").unwrap_or_default();
            if src.is_empty() {
                String::new()
            } else {
                format!("![{alt}]({src})")
            }
        }
        "strong" | "b" => {
            let inner = tidy(&inline_text(dom, styles, id));
            if inner.is_empty() {
                String::new()
            } else {
                format!("**{inner}**")
            }
        }
        "em" | "i" => {
            let inner = tidy(&inline_text(dom, styles, id));
            if inner.is_empty() {
                String::new()
            } else {
                format!("*{inner}*")
            }
        }
        "code" => {
            let inner = raw_text(dom, id);
            let collapsed = inner.split_whitespace().collect::<Vec<_>>().join(" ");
            if collapsed.is_empty() {
                String::new()
            } else {
                format!("`{collapsed}`")
            }
        }
        "a" => {
            let inner = tidy(&inline_text(dom, styles, id));
            match dom.attribute(id, "href") {
                Some(href) if !inner.is_empty() && !href.trim().is_empty() => {
                    format!("[{inner}]({href})")
                }
                _ => inner,
            }
        }
        _ => inline_text(dom, styles, id),
    }
}
