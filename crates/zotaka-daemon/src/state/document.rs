use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use zotaka_protocol::CookieInfo;

use super::{History, SessionState};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateDocument {
    #[serde(default)]
    pub session: String,
    #[serde(default)]
    pub cookies: BTreeMap<String, String>,
    #[serde(default)]
    pub cookie_jar: Vec<CookieInfo>,
    #[serde(default)]
    pub local_storage: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    pub session_storage: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    pub history: History,
    #[serde(default)]
    pub saved_at: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AppliedState {
    pub cookies: usize,
    pub local_origins: usize,
}

#[derive(Debug)]
pub enum StateError {
    Malformed(String),
    Quota(String),
    Io(String),
}

impl fmt::Display for StateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(message) => write!(formatter, "malformed state: {message}"),
            Self::Quota(message) => write!(formatter, "quota exceeded: {message}"),
            Self::Io(message) => write!(formatter, "state io error: {message}"),
        }
    }
}

impl SessionState {
    pub fn document(&mut self, session: &str) -> StateDocument {
        StateDocument {
            session: session.to_owned(),
            cookies: self.cookies.legacy_map(),
            cookie_jar: self.cookies.cookies_info(),
            local_storage: self.storage.local.clone(),
            session_storage: self.storage.session.clone(),
            history: self.history.clone(),
            saved_at: now_unix(),
        }
    }

    pub fn save(&mut self, state_dir: &Path, session: &str) -> io::Result<PathBuf> {
        let mut builder = DirBuilder::new();
        builder.recursive(true).mode(0o700).create(state_dir)?;
        let document = self.document(session);
        let bytes = serde_json::to_vec_pretty(&document).map_err(io::Error::other)?;
        let path = state_dir.join(format!("{session}.json"));
        write_private(&path, &bytes)?;
        Ok(path)
    }

    pub fn load(state_dir: &Path, session: &str) -> Result<Option<StateDocument>, StateError> {
        let path = state_dir.join(format!("{session}.json"));
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(StateError::Io(format!("{}: {error}", path.display()))),
        };
        let document: StateDocument = serde_json::from_slice(&bytes).map_err(|error| {
            StateError::Malformed(format!(
                "{}: invalid state document at line {} column {}",
                path.display(),
                error.line(),
                error.column()
            ))
        })?;
        Ok(Some(document))
    }

    pub fn apply_document(&mut self, document: &StateDocument) -> Result<AppliedState, StateError> {
        self.storage
            .import_local(&document.local_storage)
            .map_err(|message| {
                if message.starts_with("storage quota exceeded") {
                    StateError::Quota(message)
                } else {
                    StateError::Malformed(message)
                }
            })?;
        let mut cookies = 0;
        for cookie in &document.cookie_jar {
            if self.cookies.import_info(cookie) {
                cookies += 1;
            }
        }
        let local_origins = document
            .local_storage
            .iter()
            .filter(|(_, entries)| !entries.is_empty())
            .count();
        Ok(AppliedState {
            cookies,
            local_origins,
        })
    }
}

pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    file.write_all(bytes)
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}
