use std::fs;
use std::io;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::Arc;
use std::thread;

use serde_json::Value;
use zotaka_protocol::{ErrorCode, ProtocolError, Request, Response};

use super::frame::{self, FrameError};
use crate::config::DaemonConfig;
use crate::daemon::Daemon;

pub fn run(socket_path: std::path::PathBuf, config: DaemonConfig) -> io::Result<()> {
    prepare_socket(&socket_path)?;
    let daemon = Daemon::start(socket_path.clone(), config);
    let listener = match UnixListener::bind(&socket_path) {
        Ok(listener) => listener,
        Err(error) => {
            daemon.shutdown();
            return Err(error);
        }
    };
    if let Err(error) = fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600)) {
        daemon.shutdown();
        let _ = fs::remove_file(&socket_path);
        return Err(error);
    }
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                if daemon.shutdown_requested() {
                    break;
                }
                let shared = Arc::clone(&daemon);
                thread::spawn(move || handle_connection(stream, shared));
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => {
                if daemon.shutdown_requested() {
                    break;
                }
                daemon.shutdown();
                let _ = fs::remove_file(&socket_path);
                return Err(error);
            }
        }
    }
    daemon.shutdown();
    let _ = fs::remove_file(&socket_path);
    Ok(())
}

fn prepare_socket(socket_path: &Path) -> io::Result<()> {
    if let Some(parent) = socket_path.parent()
        && !parent.as_os_str().is_empty()
        && !parent.exists()
    {
        fs::create_dir_all(parent)?;
        fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
    }
    let Ok(metadata) = fs::symlink_metadata(socket_path) else {
        return Ok(());
    };
    if !metadata.file_type().is_socket() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "socket path exists and is not a socket",
        ));
    }
    let owner_uid = fs::metadata("/proc/self").map(|meta| meta.uid()).ok();
    if owner_uid != Some(metadata.uid()) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "existing socket is not owned by the current user",
        ));
    }
    match UnixStream::connect(socket_path) {
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AddrInUse,
            "daemon is already running at this socket",
        )),
        Err(_) => fs::remove_file(socket_path),
    }
}

fn handle_connection(stream: UnixStream, daemon: Arc<Daemon>) {
    let line = match frame::read_request_line(&stream) {
        Ok(line) => line,
        Err(error) => {
            if let Some(error) = frame_error(error) {
                let _ = frame::write_response(&stream, &Response::failure(error));
            }
            return;
        }
    };
    let request = match parse_request(&line) {
        Ok(request) => request,
        Err(error) => {
            let _ = frame::write_response(&stream, &Response::failure(error));
            return;
        }
    };
    let outcome = daemon.dispatch(request);
    let _ = frame::write_response(&stream, &outcome.response);
    if outcome.shutdown {
        daemon.request_shutdown();
    }
}

fn frame_error(error: FrameError) -> Option<ProtocolError> {
    match error {
        FrameError::Empty => Some(ProtocolError::new(
            ErrorCode::MalformedJson,
            "request is empty",
        )),
        FrameError::TooLarge => Some(ProtocolError::new(
            ErrorCode::MalformedRequest,
            "request exceeds 1 MiB",
        )),
        FrameError::InvalidUtf8 => Some(ProtocolError::new(
            ErrorCode::MalformedJson,
            "request is not valid UTF-8",
        )),
        FrameError::Io => None,
    }
}

fn parse_request(line: &str) -> Result<Request, ProtocolError> {
    let value: Value = serde_json::from_str(line).map_err(|error| {
        ProtocolError::new(ErrorCode::MalformedJson, format!("malformed JSON: {error}"))
    })?;
    if !value.is_object() {
        return Err(ProtocolError::new(
            ErrorCode::MalformedRequest,
            "request must be a JSON object",
        ));
    }
    let request: Request = serde_json::from_value(value).map_err(|error| {
        ProtocolError::new(
            ErrorCode::MalformedRequest,
            format!("invalid request: {error}"),
        )
    })?;
    if request.verb.trim().is_empty() {
        return Err(ProtocolError::new(
            ErrorCode::MalformedRequest,
            "request verb must not be empty",
        ));
    }
    Ok(request)
}
