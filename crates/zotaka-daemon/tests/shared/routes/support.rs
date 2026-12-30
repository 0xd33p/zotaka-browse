pub struct FixtureResponse {
    pub status: &'static str,
    pub content_type: &'static str,
    pub body: Vec<u8>,
    pub extra_headers: String,
}

pub enum RouteResponse {
    Response(FixtureResponse),
    Close,
}

pub fn text(status: &'static str, content_type: &'static str, body: &str) -> RouteResponse {
    RouteResponse::Response(FixtureResponse {
        status,
        content_type,
        body: body.as_bytes().to_vec(),
        extra_headers: String::new(),
    })
}

pub fn html(body: &str) -> RouteResponse {
    text("200 OK", "text/html; charset=utf-8", body)
}

pub fn javascript(body: &str) -> RouteResponse {
    text("200 OK", "text/javascript; charset=utf-8", body)
}

pub fn raw(status: &'static str, content_type: &'static str, body: Vec<u8>) -> RouteResponse {
    RouteResponse::Response(FixtureResponse {
        status,
        content_type,
        body,
        extra_headers: String::new(),
    })
}

pub fn utf16le_bom(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xFE];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}

pub fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn json(body: &str) -> RouteResponse {
    RouteResponse::Response(FixtureResponse {
        status: "200 OK",
        content_type: "application/json; charset=utf-8",
        body: body.as_bytes().to_vec(),
        extra_headers: String::new(),
    })
}

pub fn header_value<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(header, _)| header.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                output.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(value) => {
                        output.push(value);
                        index += 3;
                    }
                    Err(_) => {
                        output.push(bytes[index]);
                        index += 1;
                    }
                }
            }
            byte => {
                output.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&output).into_owned()
}

pub fn actions_result_page(query: &str) -> String {
    let mut paragraphs = String::new();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        paragraphs.push_str(&format!(
            "<p>{}={}</p>",
            html_escape(&percent_decode(name)),
            html_escape(&percent_decode(value))
        ));
    }
    format!(
        "<html><head><title>Actions Result</title></head><body><h1>Submitted</h1>{paragraphs}</body></html>"
    )
}
