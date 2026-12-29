use super::inline::{inline_element, inline_text};
use super::{is_block_tag, is_hidden, is_skipped, local, raw_text, tidy, visible_children};
use crate::css::StyleMap;
use crate::dom::{Dom, NodeId};

pub(crate) fn markdown(dom: &Dom, styles: &StyleMap) -> String {
    let mut output = String::new();
    let start = dom.find_element("body").unwrap_or_else(|| dom.document());
    render_block(dom, styles, start, &mut output);
    let trimmed = output.trim_end();
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("{trimmed}\n")
    }
}

fn push_block(output: &mut String, block: &str) {
    let trimmed = block.trim();
    if trimmed.is_empty() {
        return;
    }
    if !output.is_empty() {
        output.push_str("\n\n");
    }
    output.push_str(trimmed);
}

fn render_block(dom: &Dom, styles: &StyleMap, id: NodeId, output: &mut String) {
    if dom.is_element(id) {
        if is_skipped(dom, id) || is_hidden(dom, styles, id) {
            return;
        }
        let tag = local(dom, id).unwrap_or_default();
        match tag.as_str() {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let level = tag[1..].parse::<usize>().unwrap_or(1);
                let text = tidy(&inline_text(dom, styles, id));
                if !text.is_empty() {
                    push_block(output, &format!("{} {text}", "#".repeat(level)));
                }
                return;
            }
            "p" => {
                let text = tidy(&inline_text(dom, styles, id));
                if !text.is_empty() {
                    push_block(output, &text);
                }
                return;
            }
            "ul" | "ol" => {
                let list = render_list(dom, styles, id, 0);
                push_block(output, &list);
                return;
            }
            "blockquote" => {
                let mut inner = String::new();
                render_block_children(dom, styles, id, &mut inner);
                if inner.is_empty() {
                    let text = tidy(&inline_text(dom, styles, id));
                    if !text.is_empty() {
                        push_block(output, &format!("> {text}"));
                    }
                } else {
                    let quoted: Vec<String> = inner
                        .lines()
                        .map(|line| {
                            if line.is_empty() {
                                ">".to_owned()
                            } else {
                                format!("> {line}")
                            }
                        })
                        .collect();
                    push_block(output, &quoted.join("\n"));
                }
                return;
            }
            "pre" => {
                let raw = raw_text(dom, id);
                let trimmed = raw.trim_matches('\n');
                push_block(output, &format!("```\n{trimmed}\n```"));
                return;
            }
            "hr" => {
                push_block(output, "---");
                return;
            }
            "table" => {
                let table = render_table(dom, styles, id);
                push_block(output, &table);
                return;
            }
            _ => {}
        }
    }
    render_block_children(dom, styles, id, output);
}

fn render_block_children(dom: &Dom, styles: &StyleMap, id: NodeId, output: &mut String) {
    let mut inline_run = String::new();
    for child in dom.children(id) {
        if let Some(text) = dom.text_of(child) {
            inline_run.push_str(&text);
            continue;
        }
        if !dom.is_element(child) {
            continue;
        }
        if is_skipped(dom, child) || is_hidden(dom, styles, child) {
            continue;
        }
        let tag = local(dom, child).unwrap_or_default();
        if is_block_tag(&tag) {
            flush_inline(output, &mut inline_run);
            render_block(dom, styles, child, output);
        } else {
            inline_run.push_str(&inline_element(dom, styles, child));
        }
    }
    flush_inline(output, &mut inline_run);
}

fn flush_inline(output: &mut String, buffer: &mut String) {
    let text = tidy(buffer);
    buffer.clear();
    if !text.is_empty() {
        push_block(output, &text);
    }
}

fn render_list(dom: &Dom, styles: &StyleMap, id: NodeId, depth: usize) -> String {
    let ordered = local(dom, id).as_deref() == Some("ol");
    let indent = "  ".repeat(depth);
    let mut lines = Vec::new();
    let mut index = 1usize;
    for child in dom.children(id) {
        if !dom.is_element(child) {
            continue;
        }
        if local(dom, child).as_deref() != Some("li") {
            continue;
        }
        if is_hidden(dom, styles, child) {
            continue;
        }
        let marker = if ordered {
            format!("{index}. ")
        } else {
            "- ".to_owned()
        };
        index += 1;
        let mut content = String::new();
        let mut nested = Vec::new();
        for part in dom.children(child) {
            if dom.is_element(part) {
                let tag = local(dom, part).unwrap_or_default();
                if tag == "ul" || tag == "ol" {
                    nested.push(part);
                    continue;
                }
                if is_block_tag(&tag) {
                    let rendered = inline_text(dom, styles, part);
                    if !rendered.trim().is_empty() {
                        if !content.is_empty() {
                            content.push(' ');
                        }
                        content.push_str(&rendered);
                    }
                    continue;
                }
                content.push_str(&inline_element(dom, styles, part));
            } else if let Some(text) = dom.text_of(part) {
                content.push_str(&text);
            }
        }
        lines.push(format!("{indent}{marker}{}", tidy(&content)));
        for part in nested {
            let rendered = render_list(dom, styles, part, depth + 1);
            if !rendered.is_empty() {
                lines.push(rendered);
            }
        }
    }
    lines.join("\n")
}

fn render_table(dom: &Dom, styles: &StyleMap, id: NodeId) -> String {
    let mut rows = Vec::new();
    collect_rows(dom, id, &mut rows);
    let mut lines = Vec::new();
    for row in rows {
        let mut cells = Vec::new();
        for child in visible_children(dom, styles, row) {
            if dom.is_element(child) {
                let text = tidy(&inline_text(dom, styles, child));
                cells.push(text);
            }
        }
        if !cells.is_empty() {
            lines.push(cells.join(" | "));
        }
    }
    lines.join("\n")
}

fn collect_rows(dom: &Dom, id: NodeId, rows: &mut Vec<NodeId>) {
    for child in dom.children(id) {
        if !dom.is_element(child) {
            continue;
        }
        match local(dom, child).as_deref() {
            Some("tr") => rows.push(child),
            Some("thead" | "tbody" | "tfoot") => collect_rows(dom, child, rows),
            _ => {}
        }
    }
}
