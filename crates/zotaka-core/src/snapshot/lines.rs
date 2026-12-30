pub(crate) struct Line {
    pub depth: u32,
    pub role: Option<&'static str>,
    pub name: String,
    pub level: Option<u32>,
    pub reference: Option<u64>,
    pub geometry: String,
    pub interactive: bool,
}

impl Line {
    pub fn render(&self) -> String {
        let indent = "  ".repeat(self.depth as usize);
        let Some(role) = self.role else {
            let mut line = format!("{indent}- text \"{}\"", escape_name(&self.name));
            line.push_str(&self.geometry);
            return line;
        };
        let mut line = format!("{indent}- {role}");
        if !self.name.is_empty() {
            line.push_str(" \"");
            line.push_str(&escape_name(&self.name));
            line.push('"');
        }
        if let Some(level) = self.level {
            line.push_str(&format!(" [level={level}]"));
        }
        if let Some(reference) = self.reference {
            line.push_str(&format!(" [ref=e{reference}]"));
        }
        line.push_str(&self.geometry);
        line
    }
}

pub(crate) fn dedupe(lines: Vec<Line>) -> Vec<Line> {
    let mut output: Vec<Line> = Vec::with_capacity(lines.len());
    let mut last_at_depth: Vec<Option<usize>> = Vec::new();
    for mut line in lines {
        let depth = line.depth as usize;
        last_at_depth.truncate(depth + 1);
        while last_at_depth.len() <= depth {
            last_at_depth.push(None);
        }
        let parent = if depth > 0 {
            last_at_depth[depth - 1]
        } else {
            None
        };
        if let Some(parent_index) = parent
            && output[parent_index].role.is_some()
            && !line.name.is_empty()
            && output[parent_index].name == line.name
        {
            if line.role.is_none() {
                continue;
            }
            if output[parent_index].interactive {
                line.name.clear();
            } else {
                output[parent_index].name.clear();
            }
        }
        let index = output.len();
        output.push(line);
        last_at_depth[depth] = Some(index);
    }
    output
}

fn escape_name(name: &str) -> String {
    let mut escaped = String::with_capacity(name.len());
    for character in name.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            other => escaped.push(other),
        }
    }
    escaped
}
