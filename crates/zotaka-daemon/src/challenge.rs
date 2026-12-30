use zotaka_protocol::header_value;

const SCAN_LIMIT: usize = 256 * 1024;

const CLOUDFLARE_INFRA: &[&str] = &[
    "_cf_chl_opt",
    "cf_chl_",
    "cf-chl-",
    "__cf_chl",
    "cf-browser-verification",
    "/cdn-cgi/challenge-platform/",
];
const DATADOME_INFRA: &[&str] = &[
    "captcha-delivery.com",
    "dd_cookie_test",
    "interstitial.datadome.co",
];
const AKAMAI_INFRA: &[&str] = &["bm-verify", "sec-if-cpt"];
const HUMAN_INFRA: &[&str] = &["px-captcha", "_pxcaptcha", "captcha.px-cdn.net"];
const RECAPTCHA_INFRA: &[&str] = &["google.com/sorry", "/sorry/index"];

const CLOUDFLARE_ERROR_MARKERS: &[&str] = &[
    "cf-turnstile",
    "challenges.cloudflare.com",
    "turnstile",
    "cloudflare challenge",
    "cloudflare captcha",
];
const DATADOME_ERROR_MARKERS: &[&str] = &[
    "datadome challenge",
    "datadome captcha",
    "datadome block",
    "datadome-block",
    "datadome",
];
const AKAMAI_ERROR_MARKERS: &[&str] = &[
    "akamai bot",
    "akamai challenge",
    "akamai reference",
    "edgesuite.net",
    "reference #18",
    "_abck",
    "akam/",
];
const HUMAN_ERROR_MARKERS: &[&str] = &[
    "perimeterx challenge",
    "perimeterx",
    "px-cdn.net",
    "_pxhd",
    "human challenge",
    "human verification",
];
const RECAPTCHA_ERROR_MARKERS: &[&str] = &[
    "g-recaptcha",
    "grecaptcha",
    "recaptcha/api",
    "recaptcha.net",
    "google.com/recaptcha",
    "recaptcha challenge",
    "recaptcha",
    "unusual traffic",
];

pub fn detect(status: u16, headers: &[(String, String)], body: &[u8]) -> Option<&'static str> {
    if !matches!(status, 200 | 403 | 429) {
        return None;
    }
    if headers.iter().any(|(name, value)| {
        name.eq_ignore_ascii_case("cf-mitigated") && value.trim().eq_ignore_ascii_case("challenge")
    }) {
        return Some("cloudflare");
    }
    if !is_markup(headers) || is_attachment(headers) {
        return None;
    }
    let scan = &body[..body.len().min(SCAN_LIMIT)];
    if let Some(vendor) = infrastructure_vendor(scan) {
        return Some(vendor);
    }
    if status != 200
        && let Some(vendor) = error_vendor(scan)
    {
        return Some(vendor);
    }
    extract_title(scan).and_then(|title| title_vendor(&title))
}

fn infrastructure_vendor(scan: &[u8]) -> Option<&'static str> {
    if contains_any(scan, CLOUDFLARE_INFRA) {
        return Some("cloudflare");
    }
    if contains_any(scan, DATADOME_INFRA) {
        return Some("datadome");
    }
    if contains_any(scan, AKAMAI_INFRA) {
        return Some("akamai");
    }
    if contains_any(scan, HUMAN_INFRA) {
        return Some("human");
    }
    if contains_any(scan, RECAPTCHA_INFRA) {
        return Some("recaptcha");
    }
    None
}

fn error_vendor(scan: &[u8]) -> Option<&'static str> {
    if contains_any(scan, CLOUDFLARE_ERROR_MARKERS) {
        return Some("cloudflare");
    }
    if contains_any(scan, DATADOME_ERROR_MARKERS) {
        return Some("datadome");
    }
    if contains_any(scan, AKAMAI_ERROR_MARKERS) {
        return Some("akamai");
    }
    if contains_any(scan, HUMAN_ERROR_MARKERS) {
        return Some("human");
    }
    if contains_any(scan, RECAPTCHA_ERROR_MARKERS) {
        return Some("recaptcha");
    }
    None
}

fn title_vendor(title: &str) -> Option<&'static str> {
    if title.starts_with("just a moment")
        || title.starts_with("attention required! | cloudflare")
        || title.starts_with("checking your browser")
    {
        return Some("cloudflare");
    }
    if title.starts_with("datadome") {
        return Some("datadome");
    }
    if title.starts_with("human verification") || title.starts_with("verify you are human") {
        return Some("human");
    }
    if title == "sorry"
        || title.starts_with("sorry...")
        || title.starts_with("sorry…")
        || title == "verify"
    {
        return Some("recaptcha");
    }
    if title.starts_with("access denied") {
        return Some("akamai");
    }
    None
}

fn extract_title(body: &[u8]) -> Option<String> {
    let start = find_ignore_ascii_case(body, b"<title")? + b"<title".len();
    let open_end = body[start..].iter().position(|byte| *byte == b'>')? + start;
    let content_start = open_end + 1;
    let mut cursor = content_start;
    while cursor + 7 <= body.len() {
        if body[cursor] == b'<' && body[cursor..cursor + 7].eq_ignore_ascii_case(b"</title") {
            let raw = &body[content_start..cursor];
            let text = String::from_utf8_lossy(raw);
            return Some(
                text.split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_ascii_lowercase(),
            );
        }
        cursor += 1;
    }
    None
}

fn is_markup(headers: &[(String, String)]) -> bool {
    let Some(content_type) = header_value(headers, "content-type") else {
        return true;
    };
    let lower = content_type.to_ascii_lowercase();
    lower.contains("html") || lower.contains("xml") || lower.starts_with("text/plain")
}

fn is_attachment(headers: &[(String, String)]) -> bool {
    header_value(headers, "content-disposition").is_some_and(|value| {
        value
            .trim_start()
            .to_ascii_lowercase()
            .starts_with("attachment")
    })
}

fn contains_any(haystack: &[u8], markers: &[&str]) -> bool {
    markers
        .iter()
        .any(|marker| find_ignore_ascii_case(haystack, marker.as_bytes()).is_some())
}

fn find_ignore_ascii_case(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle))
}
