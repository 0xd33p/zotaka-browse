use crate::dom::{Dom, NodeId};

use super::{RoleInfo, RoleKind};

pub(crate) fn is_interactive(role: &str) -> bool {
    matches!(
        role,
        "link"
            | "button"
            | "textbox"
            | "checkbox"
            | "radio"
            | "combobox"
            | "option"
            | "slider"
            | "spinbutton"
            | "searchbox"
    )
}

pub(crate) fn classify(dom: &Dom, id: NodeId) -> RoleInfo {
    let local = dom.local_name(id).unwrap_or_default();
    if is_hidden(dom, id, &local) {
        return RoleInfo::skip();
    }
    match local.as_str() {
        "script" | "style" | "head" | "meta" | "link" | "title" | "base" | "template"
        | "noscript" | "source" | "track" | "param" | "br" | "wbr" | "svg" | "math" => {
            RoleInfo::skip()
        }
        "input" => input_role(dom, id),
        "button" => RoleInfo::new("button", RoleKind::Leaf),
        "a" if dom.has_attribute(id, "href") => RoleInfo::new("link", RoleKind::Leaf),
        "h1" => RoleInfo::heading(1),
        "h2" => RoleInfo::heading(2),
        "h3" => RoleInfo::heading(3),
        "h4" => RoleInfo::heading(4),
        "h5" => RoleInfo::heading(5),
        "h6" => RoleInfo::heading(6),
        "img" => RoleInfo::new("img", RoleKind::Leaf),
        "textarea" => RoleInfo::new("textbox", RoleKind::Leaf),
        "select" => RoleInfo::new("combobox", RoleKind::Leaf),
        "option" => RoleInfo::new("option", RoleKind::Leaf),
        "p" => RoleInfo::new("paragraph", RoleKind::TextContainer),
        "li" => RoleInfo::new("listitem", RoleKind::TextContainer),
        "td" => RoleInfo::new("cell", RoleKind::TextContainer),
        "th" => RoleInfo::new("columnheader", RoleKind::TextContainer),
        "dt" => RoleInfo::new("term", RoleKind::TextContainer),
        "dd" => RoleInfo::new("definition", RoleKind::TextContainer),
        "blockquote" => RoleInfo::new("blockquote", RoleKind::TextContainer),
        "figcaption" | "caption" => RoleInfo::new("caption", RoleKind::TextContainer),
        "label" => RoleInfo::new("", RoleKind::Label),
        "ul" | "ol" => RoleInfo::new("list", RoleKind::Container),
        "nav" => RoleInfo::new("navigation", RoleKind::Container),
        "main" => RoleInfo::new("main", RoleKind::Container),
        "header" => RoleInfo::new("banner", RoleKind::Container),
        "footer" => RoleInfo::new("contentinfo", RoleKind::Container),
        "aside" => RoleInfo::new("complementary", RoleKind::Container),
        "article" => RoleInfo::new("article", RoleKind::Container),
        "section" => {
            if has_label_attribute(dom, id) {
                RoleInfo::new("region", RoleKind::Container)
            } else {
                RoleInfo::transparent()
            }
        }
        "form" => RoleInfo::new("form", RoleKind::Container),
        "table" => RoleInfo::new("table", RoleKind::Container),
        "tr" => RoleInfo::new("row", RoleKind::Container),
        "dialog" => RoleInfo::new("dialog", RoleKind::Container),
        "figure" => RoleInfo::new("figure", RoleKind::Container),
        "iframe" => RoleInfo::new("iframe", RoleKind::Leaf),
        _ => RoleInfo::transparent(),
    }
}

fn input_role(dom: &Dom, id: NodeId) -> RoleInfo {
    let input_type = dom
        .attribute(id, "type")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let role = match input_type.as_str() {
        "hidden" => return RoleInfo::skip(),
        "submit" | "button" | "reset" | "image" => "button",
        "checkbox" => "checkbox",
        "radio" => "radio",
        "range" => "slider",
        "number" => "spinbutton",
        "search" => "searchbox",
        _ => "textbox",
    };
    RoleInfo::new(role, RoleKind::Leaf)
}

fn is_hidden(dom: &Dom, id: NodeId, local: &str) -> bool {
    if local == "input"
        && dom
            .attribute(id, "type")
            .unwrap_or_default()
            .trim()
            .eq_ignore_ascii_case("hidden")
    {
        return true;
    }
    if dom.has_attribute(id, "hidden") {
        return true;
    }
    if dom
        .attribute(id, "aria-hidden")
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("true"))
    {
        return true;
    }
    if let Some(role) = dom.attribute(id, "role") {
        let role = role.trim().to_ascii_lowercase();
        if matches!(role.as_str(), "presentation" | "none") {
            return true;
        }
    }
    if let Some(style) = dom.attribute(id, "style") {
        let compact: String = style
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();
        if compact.contains("display:none") || compact.contains("visibility:hidden") {
            return true;
        }
    }
    false
}

pub(crate) fn has_label_attribute(dom: &Dom, id: NodeId) -> bool {
    dom.attribute(id, "aria-label")
        .is_some_and(|value| !value.trim().is_empty())
        || dom.has_attribute(id, "aria-labelledby")
}

fn is_inline_formatting(local: &str) -> bool {
    matches!(
        local,
        "strong"
            | "b"
            | "em"
            | "i"
            | "u"
            | "s"
            | "small"
            | "mark"
            | "span"
            | "abbr"
            | "cite"
            | "code"
            | "sub"
            | "sup"
            | "time"
            | "br"
            | "wbr"
    )
}

pub(crate) fn has_semantic_children(dom: &Dom, id: NodeId) -> bool {
    dom.children(id).into_iter().any(|child| {
        if !dom.is_element(child) {
            return false;
        }
        let local = dom.local_name(child).unwrap_or_default();
        !is_inline_formatting(&local)
    })
}
