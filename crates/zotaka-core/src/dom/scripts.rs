use super::{Dom, NodeId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptElement {
    pub src: Option<String>,
    pub module: bool,
    pub importmap: bool,
    pub inline: String,
}

impl Dom {
    pub fn scripts(&self) -> Vec<ScriptElement> {
        let mut scripts = Vec::new();
        self.collect_scripts(self.document, &mut scripts);
        scripts
    }

    fn collect_scripts(&self, id: NodeId, scripts: &mut Vec<ScriptElement>) {
        for child in self.children(id) {
            if !self.is_element(child) {
                continue;
            }
            if self.local_name(child).as_deref() == Some("script")
                && let Some(script) = self.script_element(child)
            {
                scripts.push(script);
            }
            self.collect_scripts(child, scripts);
        }
    }

    fn script_element(&self, id: NodeId) -> Option<ScriptElement> {
        let kind = self
            .attribute(id, "type")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let module = kind == "module";
        let importmap = kind == "importmap";
        let classic = kind.is_empty()
            || matches!(
                kind.as_str(),
                "text/javascript"
                    | "application/javascript"
                    | "text/ecmascript"
                    | "application/ecmascript"
                    | "application/x-javascript"
                    | "text/jscript"
            );
        if !module && !importmap && !classic {
            return None;
        }
        let src = if importmap {
            None
        } else {
            self.attribute(id, "src")
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        let inline = if src.is_none() {
            self.raw_text(id)
        } else {
            String::new()
        };
        Some(ScriptElement {
            src,
            module,
            importmap,
            inline,
        })
    }
}
