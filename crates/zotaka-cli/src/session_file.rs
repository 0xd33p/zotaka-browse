use std::fs;
use std::path::{Path, PathBuf};

const LAST_SESSION_FILE: &str = "last-session";

pub fn read_last_session(socket_path: &Path) -> Option<String> {
    let contents = fs::read_to_string(last_session_path(socket_path)).ok()?;
    let trimmed = contents.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

pub fn write_last_session(socket_path: &Path, session: &str) {
    let path = last_session_path(socket_path);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, format!("{session}\n"));
}

fn last_session_path(socket_path: &Path) -> PathBuf {
    socket_path
        .parent()
        .map(|parent| parent.join(LAST_SESSION_FILE))
        .unwrap_or_else(|| PathBuf::from(LAST_SESSION_FILE))
}
