use std::net::IpAddr;

use url::Url;
use zotaka_protocol::CookieInfo;

use super::parse::{ParsedCookie, default_path, parse_cookie_string, valid_cookie_name};
use super::{Cookie, CookieJar, MAX_COOKIES, SameSite, is_secure_context, now_unix};

impl CookieJar {
    pub fn import_info(&mut self, info: &CookieInfo) -> bool {
        if !valid_cookie_name(&info.name)
            || info.value.bytes().any(|byte| byte < 0x20 || byte == 0x7f)
            || !info.path.starts_with('/')
        {
            return false;
        }
        let same_site = match info.same_site.to_ascii_lowercase().as_str() {
            "strict" => SameSite::Strict,
            "lax" => SameSite::Lax,
            "none" => SameSite::None,
            _ => return false,
        };
        let Ok(url) = Url::parse(&format!("https://{}/", info.domain)) else {
            return false;
        };
        if url.host_str() != Some(info.domain.to_ascii_lowercase().as_str()) {
            return false;
        }
        let parsed = ParsedCookie {
            name: info.name.clone(),
            value: info.value.clone(),
            path: Some(info.path.clone()),
            domain: (!info.host_only).then(|| info.domain.to_ascii_lowercase()),
            expires: info.expires,
            max_age: None,
            secure: info.secure,
            http_only: info.http_only,
            same_site: Some(same_site),
        };
        if !prefix_allowed(&parsed, &url) {
            return false;
        }
        self.store_parsed(parsed, &url, false);
        true
    }

    pub fn apply_set_cookie(&mut self, header: &str, request_url: &str) {
        let Some(parsed) = parse_cookie_string(header) else {
            return;
        };
        let Ok(url) = Url::parse(request_url) else {
            return;
        };
        if !prefix_allowed(&parsed, &url) {
            return;
        }
        self.store_parsed(parsed, &url, false);
    }

    pub fn set_document_cookie(&mut self, document_url: &str, cookie: &str) {
        let Some(parsed) = parse_cookie_string(cookie) else {
            return;
        };
        let Ok(url) = Url::parse(document_url) else {
            return;
        };
        if !prefix_allowed(&parsed, &url) {
            return;
        }
        self.store_parsed(parsed, &url, true);
    }

    fn store_parsed(&mut self, parsed: ParsedCookie, url: &Url, from_document: bool) {
        let Some(host) = url.host_str().map(str::to_ascii_lowercase) else {
            return;
        };
        let request_path = if url.path().is_empty() {
            "/"
        } else {
            url.path()
        };
        let (domain, host_only) = match parsed.domain {
            Some(domain) => {
                let allows = if host.parse::<IpAddr>().is_ok() {
                    host == domain
                } else {
                    host == domain || host.ends_with(&format!(".{domain}"))
                };
                if !allows {
                    return;
                }
                (domain, false)
            }
            None => (host, true),
        };
        let path = parsed
            .path
            .filter(|value| value.starts_with('/'))
            .unwrap_or_else(|| default_path(request_path));
        let key = (parsed.name, domain, path);
        if from_document
            && self
                .entries
                .get(&key)
                .is_some_and(|existing| existing.http_only)
        {
            return;
        }
        let now = now_unix();
        let expires = match parsed.max_age {
            Some(max_age) if max_age <= 0 => {
                self.entries.remove(&key);
                return;
            }
            Some(max_age) => Some(now.saturating_add(max_age as u64)),
            None => parsed.expires,
        };
        if expires.is_some_and(|timestamp| timestamp <= now) {
            self.entries.remove(&key);
            return;
        }
        if !self.entries.contains_key(&key) && self.entries.len() >= MAX_COOKIES {
            let evict = self
                .entries
                .iter()
                .min_by_key(|(_, cookie)| cookie.created)
                .map(|(key, _)| key.clone());
            if let Some(evict) = evict {
                self.entries.remove(&evict);
            }
        }
        let (name, domain, path) = key.clone();
        let sequence = self.sequence;
        self.sequence = self.sequence.saturating_add(1);
        self.entries.insert(
            key,
            Cookie {
                name,
                value: parsed.value,
                domain,
                path,
                expires,
                http_only: if from_document {
                    false
                } else {
                    parsed.http_only
                },
                secure: parsed.secure,
                same_site: parsed.same_site.unwrap_or(SameSite::Lax),
                host_only,
                created: sequence,
            },
        );
    }
}

fn prefix_allowed(parsed: &ParsedCookie, url: &Url) -> bool {
    if parsed.name.starts_with("__Secure-") {
        return parsed.secure && is_secure_context(url);
    }
    if parsed.name.starts_with("__Host-") {
        let request_path = if url.path().is_empty() {
            "/"
        } else {
            url.path()
        };
        let path_is_root = match parsed.path.as_deref() {
            Some(path) => path == "/",
            None => default_path(request_path) == "/",
        };
        return parsed.secure && is_secure_context(url) && parsed.domain.is_none() && path_is_root;
    }
    true
}
