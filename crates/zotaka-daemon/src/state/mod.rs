mod cookies;
mod history;
mod site;
mod storage;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use zotaka_protocol::{CookieInfo, StorageResult};

pub use cookies::CookieJar;
pub use history::{History, HistoryEntry};
pub use site::same_site;
pub use storage::{MAX_STORAGE_BYTES, SessionStorage};

#[derive(Debug, Clone, Default)]
pub struct SessionState {
    pub cookies: CookieJar,
    pub storage: SessionStorage,
    pub history: History,
}

#[derive(Serialize)]
struct SavedState<'a> {
    session: &'a str,
    cookies: BTreeMap<String, String>,
    cookie_jar: Vec<CookieInfo>,
    local_storage: &'a BTreeMap<String, BTreeMap<String, String>>,
    session_storage: &'a BTreeMap<String, BTreeMap<String, String>>,
    history: &'a History,
    saved_at: u64,
}

impl SessionState {
    pub fn cookie_header(&mut self, url: &str, top_level: bool, same_site: bool) -> Option<String> {
        self.cookies.matching_header(url, top_level, same_site)
    }

    pub fn document_cookies(&mut self, url: &str) -> String {
        self.cookies.document_cookies(url)
    }

    pub fn storage_result(&self, session: &str) -> StorageResult {
        StorageResult {
            session: session.to_owned(),
            local_storage: self.storage.local.clone(),
            session_storage: self.storage.session.clone(),
        }
    }

    pub fn apply_session_op(
        &mut self,
        op: zotaka_protocol::SessionOp,
    ) -> zotaka_protocol::SessionReply {
        use zotaka_protocol::{SessionOp, SessionReply};
        match op {
            SessionOp::Cookies { url } => {
                SessionReply::Text(Some(self.cookies.document_cookies(&url)))
            }
            SessionOp::SetCookie { url, cookie } => {
                self.cookies.set_document_cookie(&url, &cookie);
                SessionReply::Ok
            }
            SessionOp::StorageList { kind, url } => match self.storage.entries(kind, &url) {
                Ok(entries) => SessionReply::Entries(entries),
                Err(message) => SessionReply::Error(message),
            },
            SessionOp::StorageGet { kind, url, key } => match self.storage.get(kind, &url, &key) {
                Ok(value) => SessionReply::Text(value),
                Err(message) => SessionReply::Error(message),
            },
            SessionOp::StorageSet {
                kind,
                url,
                key,
                value,
            } => match self.storage.set(kind, &url, &key, &value) {
                Ok(()) => SessionReply::Ok,
                Err(message) => SessionReply::Error(message),
            },
            SessionOp::StorageRemove { kind, url, key } => {
                match self.storage.remove(kind, &url, &key) {
                    Ok(()) => SessionReply::Ok,
                    Err(message) => SessionReply::Error(message),
                }
            }
            SessionOp::StorageClear { kind, url } => match self.storage.clear(kind, &url) {
                Ok(()) => SessionReply::Ok,
                Err(message) => SessionReply::Error(message),
            },
            SessionOp::HistoryState => SessionReply::Text(Some(self.history.state().to_owned())),
            SessionOp::HistoryLength => SessionReply::Count(self.history.length()),
            SessionOp::HistoryPush { url, state } => {
                self.history.push(&url, &state);
                SessionReply::Ok
            }
            SessionOp::HistoryReplace { url, state } => {
                self.history.replace(&url, &state);
                SessionReply::Ok
            }
            SessionOp::HistoryGo { delta } => match self.history.go(delta) {
                Some(entry) => SessionReply::HistoryMove {
                    moved: true,
                    url: entry.url,
                    state: entry.state,
                },
                None => SessionReply::HistoryMove {
                    moved: false,
                    url: String::new(),
                    state: "null".to_owned(),
                },
            },
        }
    }

    pub fn save(&mut self, state_dir: &Path, session: &str) -> std::io::Result<PathBuf> {
        fs::create_dir_all(state_dir)?;
        let saved_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        let cookies = self.cookies.legacy_map();
        let cookie_jar = self.cookies.cookies_info();
        let payload = SavedState {
            session,
            cookies,
            cookie_jar,
            local_storage: &self.storage.local,
            session_storage: &self.storage.session,
            history: &self.history,
            saved_at,
        };
        let bytes = serde_json::to_vec_pretty(&payload).map_err(std::io::Error::other)?;
        let path = state_dir.join(format!("{session}.json"));
        fs::write(&path, bytes)?;
        Ok(path)
    }
}

pub use storage::origin_of;
