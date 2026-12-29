use super::{Dom, NodeData, NodeId};

const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

impl Dom {
    pub fn inner_html(&self, id: NodeId) -> String {
        let mut output = String::new();
        for child in self.children(id) {
            self.serialize_node(child, &mut output, false);
        }
        output
    }

    fn serialize_node(&self, id: NodeId, output: &mut String, raw_text: bool) {
        match &self.node(id).data {
            NodeData::Text(text) => {
                let text = text.borrow();
                if raw_text {
                    output.push_str(&text);
                } else {
                    escape_text(&text, output);
                }
            }
            NodeData::Comment(text) => {
                output.push_str("<!--");
                output.push_str(text);
                output.push_str("-->");
            }
            NodeData::Element { name, attrs, .. } => {
                let local = name.local.as_ref();
                output.push('<');
                output.push_str(local);
                for (key, value) in attrs.borrow().iter() {
                    output.push(' ');
                    output.push_str(key);
                    output.push_str("=\"");
                    escape_attribute(value, output);
                    output.push('"');
                }
                output.push('>');
                if VOID_ELEMENTS.contains(&local) {
                    return;
                }
                let raw = matches!(local, "script" | "style");
                for child in self.children(id) {
                    self.serialize_node(child, output, raw);
                }
                output.push_str("</");
                output.push_str(local);
                output.push('>');
            }
            NodeData::Document | NodeData::Fragment => {
                for child in self.children(id) {
                    self.serialize_node(child, output, raw_text);
                }
            }
            NodeData::Doctype { name } => {
                output.push_str("<!DOCTYPE ");
                output.push_str(name);
                output.push('>');
            }
            NodeData::ProcessingInstruction { .. } => {}
        }
    }
}

pub(crate) fn escape_text(text: &str, output: &mut String) {
    for character in text.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            other => output.push(other),
        }
    }
}

fn escape_attribute(value: &str, output: &mut String) {
    for character in value.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '"' => output.push_str("&quot;"),
            '<' => output.push_str("&lt;"),
            other => output.push(other),
        }
    }
}
