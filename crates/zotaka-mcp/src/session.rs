use std::fs;
use std::path::{Path, PathBuf};

use zotaka_protocol::{ErrorCode, ProtocolError};

const LAST_SESSION_FILE: &str = "last-session";

pub fn resolve(
    socket_path: &Path,
    browser_override: Option<&str>,
    configured: Option<&str>,
) -> Option<String> {
    if let Some(session) = browser_override.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(session.to_owned());
    }
    if let Some(session) = configured.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(session.to_owned());
    }
    read_last_session(socket_path)
}

pub fn require(
    socket_path: &Path,
    browser_override: Option<&str>,
    configured: Option<&str>,
) -> Result<String, ProtocolError> {
    resolve(socket_path, browser_override, configured).ok_or_else(|| {
        ProtocolError::new(
            ErrorCode::NotFound,
            "no session found; run zotaka open <url> first",
        )
    })
}

pub fn write_last_session(socket_path: &Path, session: &str) {
    let path = last_session_path(socket_path);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, format!("{session}\n"));
}

fn read_last_session(socket_path: &Path) -> Option<String> {
    let contents = fs::read_to_string(last_session_path(socket_path)).ok()?;
    let trimmed = contents.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn last_session_path(socket_path: &Path) -> PathBuf {
    socket_path
        .parent()
        .map(|parent| parent.join(LAST_SESSION_FILE))
        .unwrap_or_else(|| PathBuf::from(LAST_SESSION_FILE))
}
