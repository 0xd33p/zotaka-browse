use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StorageKind {
    Local,
    Session,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionOp {
    Cookies {
        url: String,
    },
    SetCookie {
        url: String,
        cookie: String,
    },
    StorageList {
        kind: StorageKind,
        url: String,
    },
    StorageGet {
        kind: StorageKind,
        url: String,
        key: String,
    },
    StorageSet {
        kind: StorageKind,
        url: String,
        key: String,
        value: String,
    },
    StorageRemove {
        kind: StorageKind,
        url: String,
        key: String,
    },
    StorageClear {
        kind: StorageKind,
        url: String,
    },
    HistoryState,
    HistoryLength,
    HistoryPush {
        url: String,
        state: String,
    },
    HistoryReplace {
        url: String,
        state: String,
    },
    HistoryGo {
        delta: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionReply {
    Ok,
    Error(String),
    Text(Option<String>),
    Entries(Vec<(String, String)>),
    Count(u64),
    HistoryMove {
        moved: bool,
        url: String,
        state: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CookieInfo {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<u64>,
    pub http_only: bool,
    pub secure: bool,
    pub same_site: String,
    pub host_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CookiesResult {
    pub session: String,
    pub cookies: Vec<CookieInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageResult {
    pub session: String,
    pub local_storage: BTreeMap<String, BTreeMap<String, String>>,
    pub session_storage: BTreeMap<String, BTreeMap<String, String>>,
}
