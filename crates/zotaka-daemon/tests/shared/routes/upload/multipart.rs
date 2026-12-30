use serde_json::{Value, json};

use super::super::support::header_value;
use super::sha256::sha256_hex;

pub struct UploadPart {
    pub field: String,
    pub filename: Option<String>,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

pub struct UploadBody {
    pub fields: Vec<(String, String)>,
    pub files: Vec<UploadPart>,
}

pub fn parse_multipart(headers: &[(String, String)], body: &[u8]) -> Option<UploadBody> {
    let content_type = header_value(headers, "content-type")?;
    let boundary = content_type
        .split(';')
        .filter_map(|part| part.trim().strip_prefix("boundary="))
        .next()?
        .trim_matches('"');
    if boundary.is_empty() {
        return None;
    }
    let delimiter = format!("--{boundary}");
    let delimiter_bytes = delimiter.as_bytes();
    let mut cursor = find(body, delimiter_bytes, 0)? + delimiter_bytes.len();
    let mut fields = Vec::new();
    let mut files = Vec::new();
    loop {
        if body.get(cursor..cursor + 2) == Some(b"--") {
            break;
        }
        cursor += 2;
        let header_end = find(body, b"\r\n\r\n", cursor)?;
        let header_text = String::from_utf8_lossy(&body[cursor..header_end]).into_owned();
        let content_start = header_end + 4;
        let marker = format!("\r\n--{boundary}");
        let content_end = find(body, marker.as_bytes(), content_start)?;
        let content = body[content_start..content_end].to_vec();
        let mut field = String::new();
        let mut filename = None;
        let mut part_type = None;
        for line in header_text.split("\r\n") {
            let Some((name, value)) = line.split_once(':') else {
                continue;
            };
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim();
            if name == "content-disposition" {
                field = disposition_value(value, "name").unwrap_or_default();
                filename = disposition_value(value, "filename");
            } else if name == "content-type" {
                part_type = Some(value.to_owned());
            }
        }
        if let Some(filename) = filename {
            files.push(UploadPart {
                field,
                filename: Some(filename),
                content_type: part_type,
                body: content,
            });
        } else {
            fields.push((field, String::from_utf8_lossy(&content).into_owned()));
        }
        cursor = content_end + marker.len();
    }
    Some(UploadBody { fields, files })
}

fn disposition_value(value: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=\"");
    let start = value.find(&needle)? + needle.len();
    let rest = &value[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if from > haystack.len() || needle.is_empty() {
        return None;
    }
    haystack[from..]
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|position| position + from)
}

pub fn upload_json(headers: &[(String, String)], body: &[u8]) -> Option<Value> {
    let parsed = parse_multipart(headers, body)?;
    let mut fields = serde_json::Map::new();
    for (name, value) in parsed.fields {
        fields.insert(name, Value::String(value));
    }
    let files: Vec<Value> = parsed
        .files
        .into_iter()
        .map(|part| {
            json!({
                "field": part.field,
                "filename": part.filename.unwrap_or_default(),
                "contentType": part.content_type.unwrap_or_default(),
                "bytes": part.body.len(),
                "sha256": sha256_hex(&part.body),
            })
        })
        .collect();
    Some(json!({ "fields": fields, "files": files }))
}

pub fn upload_lines(headers: &[(String, String)], body: &[u8]) -> Option<Vec<String>> {
    let parsed = parse_multipart(headers, body)?;
    let mut lines = Vec::new();
    for (name, value) in parsed.fields {
        lines.push(format!("field:{name}={value}"));
    }
    for part in parsed.files {
        lines.push(format!(
            "file:{}:filename={}",
            part.field,
            part.filename.unwrap_or_default()
        ));
        lines.push(format!(
            "file:{}:contentType={}",
            part.field,
            part.content_type.unwrap_or_default()
        ));
        lines.push(format!("file:{}:bytes={}", part.field, part.body.len()));
        lines.push(format!(
            "file:{}:sha256={}",
            part.field,
            sha256_hex(&part.body)
        ));
    }
    Some(lines)
}

pub fn upload_html(headers: &[(String, String)], body: &[u8]) -> Option<String> {
    let lines = upload_lines(headers, body)?;
    let mut paragraphs = String::new();
    for line in lines {
        paragraphs.push_str(&format!(
            "<p>{}</p>",
            super::super::support::html_escape(&line)
        ));
    }
    Some(format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Upload Result</title></head><body><h1>Upload Result</h1>{paragraphs}</body></html>"
    ))
}
