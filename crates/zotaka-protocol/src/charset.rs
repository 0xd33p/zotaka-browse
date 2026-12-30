use encoding_rs::{Encoding, REPLACEMENT, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1252};

const PRESCAN_LIMIT: usize = 1024;

pub fn decode_html(body: &[u8], content_type: Option<&str>) -> String {
    decode_document(body, content_type, true, WINDOWS_1252)
}

pub fn decode_text(body: &[u8], content_type: Option<&str>) -> String {
    decode_document(body, content_type, false, UTF_8)
}

pub fn content_type_charset(content_type: &str) -> Option<&'static Encoding> {
    for parameter in content_type.split(';').skip(1) {
        let Some((name, value)) = parameter.split_once('=') else {
            continue;
        };
        if !name.trim().eq_ignore_ascii_case("charset") {
            continue;
        }
        let label = value.trim().trim_matches('"').trim_matches('\'');
        if let Some(encoding) = Encoding::for_label(label.as_bytes())
            && encoding != REPLACEMENT
        {
            return Some(encoding);
        }
    }
    None
}

fn decode_document(
    body: &[u8],
    content_type: Option<&str>,
    prescan: bool,
    fallback: &'static Encoding,
) -> String {
    if let Some((encoding, bom_len)) = Encoding::for_bom(body) {
        return encoding
            .decode_without_bom_handling(&body[bom_len..])
            .0
            .into_owned();
    }
    if let Some(encoding) = content_type.and_then(content_type_charset) {
        return encoding.decode_without_bom_handling(body).0.into_owned();
    }
    if prescan && let Some(encoding) = prescan_meta(body) {
        return encoding.decode_without_bom_handling(body).0.into_owned();
    }
    fallback.decode_without_bom_handling(body).0.into_owned()
}

fn prescan_meta(bytes: &[u8]) -> Option<&'static Encoding> {
    let limit = bytes.len().min(PRESCAN_LIMIT);
    let mut index = 0;
    while index < limit {
        if bytes[index] != b'<' {
            index += 1;
            continue;
        }
        if bytes[index..limit].starts_with(b"<!--") {
            let offset = find_bytes(&bytes[index + 4..limit], b"-->")?;
            index = index + 4 + offset + 3;
            continue;
        }
        let mut cursor = index + 1;
        while cursor < limit && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if starts_with_ignore_ascii_case(&bytes[cursor..limit], b"meta")
            && bytes
                .get(cursor + 4)
                .is_some_and(|byte| byte.is_ascii_whitespace() || matches!(byte, b'>' | b'/'))
        {
            let (attributes, next) = parse_attributes(bytes, cursor + 4, limit);
            if let Some(encoding) = meta_encoding(&attributes) {
                return Some(encoding);
            }
            index = next.max(index + 1);
            continue;
        }
        index += 1;
    }
    None
}

fn meta_encoding(attributes: &[(String, String)]) -> Option<&'static Encoding> {
    if let Some((_, value)) = attributes.iter().find(|(name, _)| name == "charset") {
        return prescan_label(value);
    }
    let is_content_type = attributes.iter().any(|(name, value)| {
        name == "http-equiv" && value.trim().eq_ignore_ascii_case("content-type")
    });
    if !is_content_type {
        return None;
    }
    let (_, content) = attributes.iter().find(|(name, _)| name == "content")?;
    let lower = content.to_ascii_lowercase();
    let position = lower.find("charset")?;
    let rest = content[position + "charset".len()..].trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    let label = match rest.chars().next() {
        Some(quote @ ('"' | '\'')) => rest[1..].split(quote).next().unwrap_or_default(),
        _ => rest
            .split(|character: char| character == ';' || character.is_ascii_whitespace())
            .next()
            .unwrap_or_default(),
    };
    prescan_label(label)
}

fn prescan_label(label: &str) -> Option<&'static Encoding> {
    let encoding = Encoding::for_label(label.trim().as_bytes())?;
    if encoding == REPLACEMENT {
        return None;
    }
    if encoding == UTF_16LE || encoding == UTF_16BE {
        return Some(UTF_8);
    }
    Some(encoding)
}

fn parse_attributes(
    bytes: &[u8],
    mut cursor: usize,
    limit: usize,
) -> (Vec<(String, String)>, usize) {
    let mut attributes = Vec::new();
    loop {
        while cursor < limit && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= limit {
            return (attributes, cursor);
        }
        if bytes[cursor] == b'>' {
            return (attributes, cursor + 1);
        }
        if bytes[cursor] == b'/' {
            cursor += 1;
            continue;
        }
        let name_start = cursor;
        while cursor < limit
            && !bytes[cursor].is_ascii_whitespace()
            && !matches!(bytes[cursor], b'=' | b'>' | b'/')
        {
            cursor += 1;
        }
        if cursor == name_start {
            cursor += 1;
            continue;
        }
        let name = String::from_utf8_lossy(&bytes[name_start..cursor]).to_ascii_lowercase();
        while cursor < limit && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        let mut value = String::new();
        if cursor < limit && bytes[cursor] == b'=' {
            cursor += 1;
            while cursor < limit && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            if cursor < limit && matches!(bytes[cursor], b'"' | b'\'') {
                let quote = bytes[cursor];
                cursor += 1;
                let value_start = cursor;
                while cursor < limit && bytes[cursor] != quote {
                    cursor += 1;
                }
                value = String::from_utf8_lossy(&bytes[value_start..cursor]).into_owned();
                if cursor < limit {
                    cursor += 1;
                }
            } else {
                let value_start = cursor;
                while cursor < limit
                    && !bytes[cursor].is_ascii_whitespace()
                    && bytes[cursor] != b'>'
                {
                    cursor += 1;
                }
                value = String::from_utf8_lossy(&bytes[value_start..cursor]).into_owned();
            }
        }
        attributes.push((name, value));
    }
}

fn starts_with_ignore_ascii_case(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.len() >= needle.len() && haystack[..needle.len()].eq_ignore_ascii_case(needle)
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}
