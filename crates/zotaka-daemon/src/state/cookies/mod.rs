use std::collections::BTreeMap;
use std::net::IpAddr;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use url::Url;
use zotaka_protocol::CookieInfo;

use parse::{ParsedCookie, parse_cookie_string};

mod parse;

const MAX_COOKIES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SameSite {
    Strict,
    Lax,
    None,
}

impl SameSite {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Strict => "strict",
            Self::Lax => "lax",
            Self::None => "none",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub expires: Option<u64>,
    pub http_only: bool,
    pub secure: bool,
    pub same_site: SameSite,
    pub host_only: bool,
    pub created: u64,
}

type CookieKey = (String, String, String);

#[derive(Debug, Clone, Default)]
pub struct CookieJar {
    entries: BTreeMap<CookieKey, Cookie>,
    sequence: u64,
}

impl CookieJar {
    pub fn apply_set_cookie(&mut self, header: &str, request_url: &str) {
        let Some(parsed) = parse_cookie_string(header) else {
            return;
        };
        let Ok(url) = Url::parse(request_url) else {
            return;
        };
        self.store_parsed(parsed, &url, false);
    }

    pub fn set_document_cookie(&mut self, document_url: &str, cookie: &str) {
        let Some(parsed) = parse_cookie_string(cookie) else {
            return;
        };
        let Ok(url) = Url::parse(document_url) else {
            return;
        };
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

    pub fn matching_header(
        &mut self,
        url: &str,
        top_level: bool,
        same_site: bool,
    ) -> Option<String> {
        self.purge_expired();
        let parsed = Url::parse(url).ok()?;
        let host = parsed.host_str()?.to_ascii_lowercase();
        let path = if parsed.path().is_empty() {
            "/"
        } else {
            parsed.path()
        };
        let secure = parsed.scheme() == "https";
        let mut matching = self
            .entries
            .values()
            .filter(|cookie| {
                domain_matches(&host, cookie)
                    && path_matches(&cookie.path, path)
                    && (!cookie.secure || secure)
                    && match cookie.same_site {
                        SameSite::Strict => same_site,
                        SameSite::Lax => same_site || top_level,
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
        let secure = parsed.scheme() == "https";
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

    fn purge_expired(&mut self) {
        let now = now_unix();
        self.entries
            .retain(|_, cookie| cookie.expires.is_none_or(|timestamp| timestamp > now));
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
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

fn default_path(request_path: &str) -> String {
    if !request_path.starts_with('/') {
        return "/".to_owned();
    }
    match request_path.rfind('/') {
        Some(0) | None => "/".to_owned(),
        Some(index) => request_path[..index].to_owned(),
    }
}

#[cfg(test)]
mod tests;
