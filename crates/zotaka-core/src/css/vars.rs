use std::collections::BTreeMap;

pub fn split_commas(raw: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let mut quote = None;
    for character in raw.chars() {
        match quote {
            Some(active) => {
                current.push(character);
                if character == active {
                    quote = None;
                }
            }
            None => match character {
                '"' | '\'' => {
                    quote = Some(character);
                    current.push(character);
                }
                '(' => {
                    depth += 1;
                    current.push(character);
                }
                ')' => {
                    depth = depth.saturating_sub(1);
                    current.push(character);
                }
                ',' if depth == 0 => {
                    parts.push(std::mem::take(&mut current).trim().to_owned());
                }
                other => current.push(other),
            },
        }
    }
    parts.push(current.trim().to_owned());
    parts
}

pub fn substitute_vars(
    raw: &str,
    custom: &BTreeMap<String, String>,
    depth: usize,
) -> Option<String> {
    if depth > 16 {
        return None;
    }
    let mut output = String::new();
    let mut rest = raw;
    while let Some(index) = rest.find("var(") {
        output.push_str(&rest[..index]);
        let after = &rest[index + 4..];
        let close = matching_paren(after)?;
        let inner = &after[..close];
        let parts = split_commas(inner);
        let name = parts.first()?.trim();
        if !name.starts_with("--") {
            return None;
        }
        let substituted = if let Some(value) = custom.get(name) {
            substitute_vars(value, custom, depth + 1)?
        } else if parts.len() > 1 {
            let fallback = parts[1..].join(",");
            substitute_vars(fallback.trim(), custom, depth + 1)?
        } else {
            return None;
        };
        output.push_str(&substituted);
        rest = &after[close + 1..];
    }
    output.push_str(rest);
    Some(output.trim().to_owned())
}

fn matching_paren(input: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote = None;
    for (index, character) in input.char_indices() {
        match quote {
            Some(active) => {
                if character == active {
                    quote = None;
                }
            }
            None => match character {
                '"' | '\'' => quote = Some(character),
                '(' => depth += 1,
                ')' => {
                    if depth == 0 {
                        return Some(index);
                    }
                    depth -= 1;
                }
                _ => {}
            },
        }
    }
    None
}
