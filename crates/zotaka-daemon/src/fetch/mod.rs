mod payload;
mod redirect;
mod request;
mod response;

use zotaka_protocol::{ProtocolError, sanitize_request_headers};

use crate::state::{CookieJar, same_site};

pub use payload::{PreparedBody, prepare_body};
pub use response::attachment_filename;

pub const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;
const MAX_REDIRECTS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchMethod {
    Get,
    Post,
}

impl FetchMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
        }
    }

    pub fn is_safe(self) -> bool {
        self == Self::Get
    }
}

pub struct FetchCookies {
    pub jar: CookieJar,
    pub top_level: bool,
    pub site_source: String,
}

pub struct FetchOptions<'a> {
    pub method: FetchMethod,
    pub body: Option<&'a [u8]>,
    pub content_type: Option<&'a str>,
    pub headers: &'a [(String, String)],
    pub accept_language: &'a str,
    pub max_body_bytes: Option<usize>,
}

pub struct SetCookie {
    pub header: String,
    pub url: String,
}

pub struct FetchedResource {
    pub url: String,
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub struct FetchOutcome {
    pub resource: Result<FetchedResource, ProtocolError>,
    pub set_cookies: Vec<SetCookie>,
}

impl FetchOutcome {
    pub fn apply_cookies(&self, jar: &mut CookieJar) {
        for cookie in &self.set_cookies {
            jar.apply_set_cookie(&cookie.header, &cookie.url);
        }
    }
}

pub fn fetch_resource(
    raw_url: &str,
    mut cookies: FetchCookies,
    options: FetchOptions<'_>,
) -> FetchOutcome {
    let mut set_cookies = Vec::new();
    let resource = fetch_inner(raw_url, &mut cookies, options, &mut set_cookies);
    FetchOutcome {
        resource,
        set_cookies,
    }
}

fn fetch_inner(
    raw_url: &str,
    cookies: &mut FetchCookies,
    options: FetchOptions<'_>,
    set_cookies: &mut Vec<SetCookie>,
) -> Result<FetchedResource, ProtocolError> {
    let sanitized = sanitize_request_headers(options.headers);
    let mut url = request::parse_url(raw_url)?;
    let mut method = options.method;
    let mut body = options.body.map(<[u8]>::to_vec);
    let mut content_type = options.content_type.map(str::to_owned);
    let mut redirects = 0usize;
    loop {
        let same_site =
            !cookies.site_source.is_empty() && same_site(&cookies.site_source, url.as_str());
        let cookie_header = cookies.jar.matching_header(
            url.as_str(),
            cookies.top_level,
            same_site,
            method.is_safe(),
        );
        let builder = request::build(request::HopRequest {
            url: &url,
            method,
            cookie_header: cookie_header.as_deref(),
            body: body.as_deref(),
            content_type: content_type.as_deref(),
            headers: &sanitized,
            accept_language: options.accept_language,
        })?;
        let response = builder.send().map_err(response::map_reqwest_error)?;
        let status = response.status();
        let hop_url = url.to_string();
        for header in response::set_cookie_headers(&response) {
            cookies.jar.apply_set_cookie(&header, &hop_url);
            set_cookies.push(SetCookie {
                header,
                url: hop_url.clone(),
            });
        }
        if let Some(location) = redirect::location(status.as_u16(), response.headers()) {
            if redirects >= MAX_REDIRECTS {
                return Err(response::fetch_error(
                    format!("too many redirects (limit {MAX_REDIRECTS})"),
                    false,
                ));
            }
            let next_url = redirect::resolve_location(&location, &url)?;
            redirect::apply_method(status.as_u16(), &mut method, &mut body, &mut content_type);
            cookies.site_source = hop_url;
            url = next_url;
            redirects += 1;
            continue;
        }
        let status_text = status.canonical_reason().unwrap_or_default().to_owned();
        let final_url = response.url().to_string();
        let headers = response::collect_headers(&response);
        let body = response::read_body_limited(response, options.max_body_bytes)?;
        return Ok(FetchedResource {
            url: final_url,
            status: status.as_u16(),
            status_text,
            headers,
            body,
        });
    }
}
