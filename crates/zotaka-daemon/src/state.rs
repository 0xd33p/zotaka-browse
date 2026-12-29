use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionState {
    pub cookies: BTreeMap<String, String>,
    pub storage: BTreeMap<String, String>,
}

#[derive(Serialize)]
struct SavedState<'a> {
    session: &'a str,
    cookies: &'a BTreeMap<String, String>,
    storage: &'a BTreeMap<String, String>,
    saved_at: u64,
}

impl SessionState {
    pub fn apply_set_cookie(&mut self, header: &str) {
        if let Some((name, value)) = parse_cookie_pair(header) {
            self.cookies.insert(name, value);
        }
    }

    pub fn cookie_header(&self) -> Option<String> {
        if self.cookies.is_empty() {
            return None;
        }
        let pairs = self
            .cookies
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>();
        Some(pairs.join("; "))
    }

    pub fn save(&self, state_dir: &Path, session: &str) -> std::io::Result<PathBuf> {
        fs::create_dir_all(state_dir)?;
        let saved_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        let payload = SavedState {
            session,
            cookies: &self.cookies,
            storage: &self.storage,
            saved_at,
        };
        let bytes = serde_json::to_vec_pretty(&payload).map_err(std::io::Error::other)?;
        let path = state_dir.join(format!("{session}.json"));
        fs::write(&path, bytes)?;
        Ok(path)
    }
}

fn parse_cookie_pair(header: &str) -> Option<(String, String)> {
    let first = header.split(';').next()?.trim();
    let (name, value) = first.split_once('=')?;
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    Some((name.to_owned(), value.trim().to_owned()))
}
