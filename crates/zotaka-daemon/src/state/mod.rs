mod cookies;
mod document;
mod history;
mod site;
mod storage;

use zotaka_protocol::StorageResult;

pub use cookies::CookieJar;
pub use document::{AppliedState, StateDocument, StateError};
pub use history::{History, HistoryEntry};
pub use site::same_site;
pub use storage::{MAX_STORAGE_BYTES, SessionStorage, StorageImportError};

#[derive(Debug, Clone, Default)]
pub struct SessionState {
    pub cookies: CookieJar,
    pub storage: SessionStorage,
    pub history: History,
}

impl SessionState {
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
}

pub use storage::origin_of;
