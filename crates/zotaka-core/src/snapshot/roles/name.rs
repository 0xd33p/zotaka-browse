use crate::dom::{Dom, NodeId};

pub(crate) fn accessible_name(dom: &Dom, id: NodeId, role: &str) -> String {
    if let Some(name) = labelled_by(dom, id) {
        return name;
    }
    if let Some(name) = dom.attribute(id, "aria-label")
        && !name.trim().is_empty()
    {
        return name;
    }
    if role == "img" {
        return dom.attribute(id, "alt").unwrap_or_default();
    }
    let local = dom.local_name(id).unwrap_or_default();
    match local.as_str() {
        "input" => return input_name(dom, id),
        "textarea" => {
            return first_non_empty([
                label_text(dom, id),
                dom.attribute(id, "placeholder").unwrap_or_default(),
                dom.attribute(id, "title").unwrap_or_default(),
            ]);
        }
        "select" => return label_text(dom, id),
        "iframe" => {
            return dom
                .attribute(id, "title")
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| dom.attribute(id, "src").unwrap_or_default());
        }
        _ => {}
    }
    if matches!(
        role,
        "heading"
            | "link"
            | "button"
            | "paragraph"
            | "listitem"
            | "cell"
            | "columnheader"
            | "term"
            | "definition"
            | "blockquote"
            | "caption"
            | "option"
    ) {
        return dom.text_content(id);
    }
    String::new()
}

fn input_name(dom: &Dom, id: NodeId) -> String {
    let input_type = dom
        .attribute(id, "type")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    match input_type.as_str() {
        "submit" => dom
            .attribute(id, "value")
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "Submit".to_owned()),
        "reset" => dom
            .attribute(id, "value")
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "Reset".to_owned()),
        "button" => dom.attribute(id, "value").unwrap_or_default(),
        "image" => first_non_empty([
            dom.attribute(id, "alt").unwrap_or_default(),
            dom.attribute(id, "value").unwrap_or_default(),
        ]),
        "checkbox" | "radio" => label_text(dom, id),
        _ => first_non_empty([
            label_text(dom, id),
            dom.attribute(id, "placeholder").unwrap_or_default(),
            dom.attribute(id, "title").unwrap_or_default(),
            dom.attribute(id, "name").unwrap_or_default(),
        ]),
    }
}

fn labelled_by(dom: &Dom, id: NodeId) -> Option<String> {
    let ids = dom.attribute(id, "aria-labelledby")?;
    let parts: Vec<String> = ids
        .split_whitespace()
        .filter_map(|value| dom.find_by_id(value))
        .map(|node| dom.text_content(node))
        .filter(|text| !text.trim().is_empty())
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

fn label_text(dom: &Dom, id: NodeId) -> String {
    if let Some(input_id) = dom.attribute(id, "id")
        && let Some(label) = dom.find_label_for(&input_id)
    {
        let text = dom.text_content(label);
        if !text.trim().is_empty() {
            return text;
        }
    }
    let mut current = dom.parent(id);
    while let Some(parent) = current {
        if dom.local_name(parent).as_deref() == Some("label") {
            let text = dom.text_content(parent);
            if !text.trim().is_empty() {
                return text;
            }
        }
        current = dom.parent(parent);
    }
    String::new()
}

fn first_non_empty<const N: usize>(values: [String; N]) -> String {
    values
        .into_iter()
        .find(|value| !value.trim().is_empty())
        .unwrap_or_default()
}
