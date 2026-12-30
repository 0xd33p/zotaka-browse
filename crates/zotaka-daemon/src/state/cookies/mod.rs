use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use url::Url;

mod parse;
mod rules;
mod store;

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

pub(super) type CookieKey = (String, String, String);

#[derive(Debug, Clone, Default)]
pub struct CookieJar {
    entries: BTreeMap<CookieKey, Cookie>,
    sequence: u64,
}

impl CookieJar {
    pub(super) fn purge_expired(&mut self) {
        let now = now_unix();
        self.entries
            .retain(|_, cookie| cookie.expires.is_none_or(|timestamp| timestamp > now));
    }
}

pub(super) fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

pub(super) fn is_secure_context(url: &Url) -> bool {
    if url.scheme().eq_ignore_ascii_case("https") {
        return true;
    }
    url.host_str().is_some_and(|host| {
        let host = host.to_ascii_lowercase();
        host == "localhost" || host.ends_with(".localhost")
    })
}

#[cfg(test)]
mod parse_tests;
#[cfg(test)]
mod tests;
