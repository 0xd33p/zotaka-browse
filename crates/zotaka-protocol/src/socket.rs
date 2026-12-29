use std::env;
use std::path::PathBuf;

pub const RUNTIME_DIR_NAME: &str = "zotaka";
pub const SOCKET_FILE_NAME: &str = "zotakad.sock";
pub const SOCKET_ENV: &str = "ZOTAKA_SOCKET";

pub fn resolve_socket_path(flag: Option<PathBuf>) -> PathBuf {
    if let Some(path) = flag {
        return path;
    }
    if let Some(path) = env::var_os(SOCKET_ENV) {
        return PathBuf::from(path);
    }
    if let Some(dir) = env::var_os("XDG_RUNTIME_DIR") {
        return PathBuf::from(dir)
            .join(RUNTIME_DIR_NAME)
            .join(SOCKET_FILE_NAME);
    }
    let user = env::var("USER").unwrap_or_else(|_| "user".to_owned());
    env::temp_dir()
        .join(format!("{RUNTIME_DIR_NAME}-{user}"))
        .join(SOCKET_FILE_NAME)
}
