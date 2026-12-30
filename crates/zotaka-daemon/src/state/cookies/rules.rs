use std::collections::BTreeMap;

use url::Url;
use zotaka_protocol::CookieInfo;

use super::{Cookie, CookieJar, SameSite, is_secure_context};

impl CookieJar {
    pub fn matching_header(
        &mut self,
        url: &str,
        top_level: bool,
        same_site: bool,
        method_safe: bool,
    ) -> Option<String> {
        self.purge_expired();
        let parsed = Url::parse(url).ok()?;
        let host = parsed.host_str()?.to_ascii_lowercase();
        let path = if parsed.path().is_empty() {
            "/"
        } else {
            parsed.path()
        };
        let secure = is_secure_context(&parsed);
        let mut matching = self
            .entries
            .values()
            .filter(|cookie| {
                domain_matches(&host, cookie)
                    && path_matches(&cookie.path, path)
                    && (!cookie.secure || secure)
                    && match cookie.same_site {
                        SameSite::Strict => same_site,
                        SameSite::Lax => same_site || (top_level && method_safe),
                        SameSite::None => true,
                    }
            })
            .collect::<Vec<_>>();
        sort_for_header(&mut matching);
        join_pairs(matching)
    }

    pub fn document_cookies(&mut self, url: &str) -> String {
        self.purge_expired();
        let Ok(parsed) = Url::parse(url) else {
            return String::new();
        };
        let Some(host) = parsed.host_str().map(str::to_ascii_lowercase) else {
            return String::new();
        };
        let path = if parsed.path().is_empty() {
            "/"
        } else {
            parsed.path()
        };
        let secure = is_secure_context(&parsed);
        let mut matching = self
            .entries
            .values()
            .filter(|cookie| {
                !cookie.http_only
                    && domain_matches(&host, cookie)
                    && path_matches(&cookie.path, path)
                    && (!cookie.secure || secure)
            })
            .collect::<Vec<_>>();
        sort_for_header(&mut matching);
        join_pairs(matching).unwrap_or_default()
    }

    pub fn cookies_info(&mut self) -> Vec<CookieInfo> {
        self.purge_expired();
        let mut cookies = self.entries.values().collect::<Vec<_>>();
        cookies.sort_by(|left, right| {
            left.domain
                .cmp(&right.domain)
                .then_with(|| left.path.cmp(&right.path))
                .then_with(|| left.name.cmp(&right.name))
        });
        cookies
            .into_iter()
            .map(|cookie| CookieInfo {
                name: cookie.name.clone(),
                value: cookie.value.clone(),
                domain: cookie.domain.clone(),
                path: cookie.path.clone(),
                expires: cookie.expires,
                http_only: cookie.http_only,
                secure: cookie.secure,
                same_site: cookie.same_site.as_str().to_owned(),
                host_only: cookie.host_only,
            })
            .collect()
    }

    pub fn legacy_map(&mut self) -> BTreeMap<String, String> {
        self.purge_expired();
        let mut map = BTreeMap::new();
        for cookie in self.entries.values() {
            map.insert(cookie.name.clone(), cookie.value.clone());
        }
        map
    }
}

fn join_pairs(cookies: Vec<&Cookie>) -> Option<String> {
    if cookies.is_empty() {
        return None;
    }
    Some(
        cookies
            .iter()
            .map(|cookie| format!("{}={}", cookie.name, cookie.value))
            .collect::<Vec<_>>()
            .join("; "),
    )
}

fn sort_for_header(cookies: &mut Vec<&Cookie>) {
    cookies.sort_by(|left, right| {
        right
            .path
            .len()
            .cmp(&left.path.len())
            .then_with(|| left.path.cmp(&right.path))
            .then_with(|| left.name.cmp(&right.name))
    });
}

fn domain_matches(host: &str, cookie: &Cookie) -> bool {
    if host == cookie.domain {
        return true;
    }
    if cookie.host_only {
        return false;
    }
    let suffix = format!(".{}", cookie.domain);
    host.ends_with(&suffix)
}

fn path_matches(cookie_path: &str, request_path: &str) -> bool {
    if request_path == cookie_path {
        return true;
    }
    if !request_path.starts_with(cookie_path) {
        return false;
    }
    if cookie_path.ends_with('/') {
        return true;
    }
    request_path.as_bytes().get(cookie_path.len()) == Some(&b'/')
}
