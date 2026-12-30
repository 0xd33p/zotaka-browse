use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read};
use std::net::TcpStream;

pub const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;
const MAX_LINE_BYTES: usize = 8192;
const MAX_HEADER_COUNT: usize = 100;

pub struct HttpRequest {
    pub method: String,
    pub path: String,
    pub headers: BTreeMap<String, String>,
    pub body: String,
}

impl HttpRequest {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }

    fn build_mcp_headers(&self) -> HttpHeaders {
        HttpHeaders {
            protocol_version: self.header("mcp-protocol-version").map(str::to_owned),
            mcp_method: self.header("mcp-method").map(str::to_owned),
            mcp_name: self.header("mcp-name").map(str::to_owned),
            mcp_session_id: self.header("mcp-session-id").map(str::to_owned),
            zotaka_session: self
                .header("x-zotaka-session")
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct HttpHeaders {
    pub protocol_version: Option<String>,
    pub mcp_method: Option<String>,
    pub mcp_name: Option<String>,
    pub mcp_session_id: Option<String>,
    pub zotaka_session: Option<String>,
}

pub struct ParseFailure {
    pub status: u16,
    pub message: String,
}

impl ParseFailure {
    fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
}

pub fn read(stream: &mut TcpStream) -> Result<(HttpRequest, HttpHeaders), ParseFailure> {
    let reader_stream = stream
        .try_clone()
        .map_err(|error| ParseFailure::new(400, format!("failed to read request: {error}")))?;
    let mut reader = BufReader::new(reader_stream);
    let request_line = read_line(&mut reader)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_ascii_uppercase();
    let target = parts.next().unwrap_or("");
    let version = parts.next().unwrap_or("");
    if method.is_empty() || target.is_empty() || !(version == "HTTP/1.1" || version == "HTTP/1.0") {
        return Err(ParseFailure::new(400, "malformed request line"));
    }
    let path = target.split('?').next().unwrap_or(target);
    if !path.starts_with('/') {
        return Err(ParseFailure::new(400, "malformed request target"));
    }
    let path = path.to_owned();
    let mut headers: BTreeMap<String, String> = BTreeMap::new();
    let mut header_count = 0;
    loop {
        let line = read_line(&mut reader)?;
        if line.is_empty() {
            break;
        }
        header_count += 1;
        if header_count > MAX_HEADER_COUNT {
            return Err(ParseFailure::new(431, "too many headers"));
        }
        let Some((name, value)) = line.split_once(':') else {
            return Err(ParseFailure::new(400, "malformed header"));
        };
        let name = name.trim().to_ascii_lowercase();
        if name.is_empty() {
            return Err(ParseFailure::new(400, "malformed header"));
        }
        let value = value.trim().to_owned();
        headers
            .entry(name)
            .and_modify(|existing| {
                existing.push_str(", ");
                existing.push_str(&value);
            })
            .or_insert(value);
    }
    if headers.contains_key("transfer-encoding") {
        return Err(ParseFailure::new(400, "Transfer-Encoding is not supported"));
    }
    let content_length = match headers.get("content-length") {
        Some(value) => value
            .trim()
            .parse::<usize>()
            .map_err(|_| ParseFailure::new(400, "invalid Content-Length"))?,
        None => 0,
    };
    if content_length > MAX_BODY_BYTES {
        return Err(ParseFailure::new(413, "request body too large"));
    }
    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader
            .read_exact(&mut body)
            .map_err(|_| ParseFailure::new(400, "incomplete request body"))?;
    }
    let body =
        String::from_utf8(body).map_err(|_| ParseFailure::new(400, "request body is not UTF-8"))?;
    let request = HttpRequest {
        method,
        path,
        headers,
        body,
    };
    let mcp_headers = request.build_mcp_headers();
    Ok((request, mcp_headers))
}

fn read_line(reader: &mut BufReader<TcpStream>) -> Result<String, ParseFailure> {
    let mut line = String::new();
    let read = reader
        .read_line(&mut line)
        .map_err(|error| ParseFailure::new(400, format!("failed to read request: {error}")))?;
    if read == 0 {
        return Err(ParseFailure::new(400, "empty request"));
    }
    if line.len() > MAX_LINE_BYTES {
        return Err(ParseFailure::new(431, "request line or header too long"));
    }
    while line.ends_with('\n') || line.ends_with('\r') {
        line.pop();
    }
    Ok(line)
}
