use std::path::PathBuf;
use std::time::Duration;

use zotaka_protocol::DEFAULT_ACCEPT_LANGUAGE;

pub const DEFAULT_MAX_TABS: u32 = 8;
pub const DEFAULT_IDLE_TIMEOUT_MS: u64 = 300_000;
pub const DEFAULT_MEMORY_MAX_BYTES: u64 = 256 * 1024 * 1024;
pub const DEFAULT_DISK_MAX_BYTES: u64 = 64 * 1024 * 1024;
pub const DEFAULT_WARM_SPARES: usize = 1;
pub const DEFAULT_PIDS_MAX: u32 = 4;
pub const DEFAULT_RETRY_AFTER_SECONDS: u64 = 1;
pub const DEFAULT_SCRIPT_TIMEOUT_MS: u32 = 1000;
pub const DEFAULT_JS_HEAP_MAX_BYTES: u64 = 64 * 1024 * 1024;
pub const DEFAULT_SETTLE_QUIET_MS: u64 = 25;
pub const DEFAULT_SETTLE_TIMEOUT_MS: u64 = 5000;
pub const DEFAULT_WAIT_TIMEOUT_MS: u64 = 5000;
pub const DEFAULT_WAIT_POLL_MS: u64 = 25;
pub const DEFAULT_UPLOAD_MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
pub const DEFAULT_MAX_REQUEST_BODY_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct DaemonConfig {
    pub max_tabs: u32,
    pub idle_timeout: Duration,
    pub memory_max_bytes: u64,
    pub disk_max_bytes: u64,
    pub warm_spares: usize,
    pub pids_max: u32,
    pub retry_after_seconds: u64,
    pub script_timeout_ms: u32,
    pub js_heap_max_bytes: u64,
    pub settle_quiet: Duration,
    pub settle_timeout: Duration,
    pub wait_timeout: Duration,
    pub wait_poll: Duration,
    pub state_dir: Option<PathBuf>,
    pub accept_language: String,
    pub upload_max_file_bytes: u64,
    pub max_request_body_bytes: u64,
    pub worker_bin: PathBuf,
}

impl DaemonConfig {
    pub fn new() -> Self {
        Self {
            max_tabs: DEFAULT_MAX_TABS,
            idle_timeout: Duration::from_millis(DEFAULT_IDLE_TIMEOUT_MS),
            memory_max_bytes: DEFAULT_MEMORY_MAX_BYTES,
            disk_max_bytes: DEFAULT_DISK_MAX_BYTES,
            warm_spares: DEFAULT_WARM_SPARES,
            pids_max: DEFAULT_PIDS_MAX,
            retry_after_seconds: DEFAULT_RETRY_AFTER_SECONDS,
            script_timeout_ms: DEFAULT_SCRIPT_TIMEOUT_MS,
            js_heap_max_bytes: DEFAULT_JS_HEAP_MAX_BYTES,
            settle_quiet: Duration::from_millis(DEFAULT_SETTLE_QUIET_MS),
            settle_timeout: Duration::from_millis(DEFAULT_SETTLE_TIMEOUT_MS),
            wait_timeout: Duration::from_millis(DEFAULT_WAIT_TIMEOUT_MS),
            wait_poll: Duration::from_millis(DEFAULT_WAIT_POLL_MS),
            state_dir: None,
            accept_language: DEFAULT_ACCEPT_LANGUAGE.to_owned(),
            upload_max_file_bytes: DEFAULT_UPLOAD_MAX_FILE_BYTES,
            max_request_body_bytes: DEFAULT_MAX_REQUEST_BODY_BYTES,
            worker_bin: resolve_worker_bin(),
        }
    }

    pub fn idle_timeout_ms(&self) -> u64 {
        self.idle_timeout.as_millis() as u64
    }
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self::new()
    }
}

pub enum ConfigError {
    UnknownArgument(String),
    MissingValue(String),
    InvalidValue(String),
}

pub fn apply_argument(
    config: &mut DaemonConfig,
    socket: &mut Option<PathBuf>,
    flag: &str,
    value: Option<String>,
) -> Result<(), ConfigError> {
    match flag {
        "--socket" => *socket = Some(PathBuf::from(require_value(flag, value)?)),
        "--max-tabs" => config.max_tabs = parse_number(flag, value)?,
        "--idle-timeout-ms" => {
            config.idle_timeout = Duration::from_millis(parse_number(flag, value)?);
        }
        "--memory-max-bytes" => config.memory_max_bytes = parse_number(flag, value)?,
        "--disk-max-bytes" => config.disk_max_bytes = parse_number(flag, value)?,
        "--warm-spares" => config.warm_spares = parse_number(flag, value)?,
        "--pids-max" => config.pids_max = parse_number(flag, value)?,
        "--script-timeout-ms" => config.script_timeout_ms = parse_number(flag, value)?,
        "--js-heap-max-bytes" => config.js_heap_max_bytes = parse_number(flag, value)?,
        "--settle-quiet-ms" => {
            config.settle_quiet = Duration::from_millis(parse_number(flag, value)?);
        }
        "--settle-timeout-ms" => {
            config.settle_timeout = Duration::from_millis(parse_number(flag, value)?);
        }
        "--wait-timeout-ms" => {
            config.wait_timeout = Duration::from_millis(parse_number(flag, value)?);
        }
        "--wait-poll-ms" => {
            config.wait_poll = Duration::from_millis(parse_number(flag, value)?);
        }
        "--state-dir" => config.state_dir = Some(PathBuf::from(require_value(flag, value)?)),
        "--upload-max-file-bytes" => {
            config.upload_max_file_bytes = parse_number(flag, value)?;
        }
        "--max-request-body-bytes" => {
            config.max_request_body_bytes = parse_number(flag, value)?;
        }
        "--accept-language" => {
            let value = require_value(flag, value)?;
            if value.trim().is_empty() || reqwest::header::HeaderValue::from_str(&value).is_err() {
                return Err(ConfigError::InvalidValue(
                    "--accept-language requires a valid header value".to_owned(),
                ));
            }
            config.accept_language = value;
        }
        other => return Err(ConfigError::UnknownArgument(other.to_owned())),
    }
    Ok(())
}

fn require_value(flag: &str, value: Option<String>) -> Result<String, ConfigError> {
    value.ok_or_else(|| ConfigError::MissingValue(flag.to_owned()))
}

fn parse_number<T: std::str::FromStr>(flag: &str, value: Option<String>) -> Result<T, ConfigError> {
    let raw = require_value(flag, value)?;
    raw.parse()
        .map_err(|_| ConfigError::InvalidValue(format!("{flag} requires a number")))
}

fn resolve_worker_bin() -> PathBuf {
    if let Some(path) = std::env::var_os("ZOTAKA_WORKER_BIN") {
        return PathBuf::from(path);
    }
    if let Ok(executable) = std::env::current_exe()
        && let Some(directory) = executable.parent()
    {
        let candidate = directory.join("zotaka-worker");
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from("zotaka-worker")
}
