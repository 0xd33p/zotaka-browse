use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::Arc;
use std::thread;

use serde_json::Value;
use zotaka_protocol::socket::RUNTIME_DIR_NAME;
use zotaka_protocol::{ErrorCode, ProtocolError, Request, Response};

use crate::daemon::Daemon;
use crate::transport::{self, FrameError};

pub fn run(socket_path: std::path::PathBuf) -> io::Result<()> {
    prepare_socket(&socket_path)?;
    let listener = UnixListener::bind(&socket_path)?;
    fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600))?;
    let daemon = Daemon::new(socket_path.clone());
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
                return Err(error);
            }
        }
    }
    let _ = fs::remove_file(&socket_path);
    Ok(())
}

fn prepare_socket(socket_path: &Path) -> io::Result<()> {
    if let Some(parent) = socket_path.parent()
        && !parent.as_os_str().is_empty()
    {
        if !parent.exists() {
            fs::create_dir_all(parent)?;
            fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
        } else if parent.file_name().and_then(|name| name.to_str()) == Some(RUNTIME_DIR_NAME) {
            fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
        }
    }
    if socket_path.exists() {
        match UnixStream::connect(socket_path) {
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    "daemon is already running at this socket",
                ));
            }
            Err(_) => fs::remove_file(socket_path)?,
        }
    }
    Ok(())
}

fn handle_connection(stream: UnixStream, daemon: Arc<Daemon>) {
    let line = match transport::read_request_line(&stream) {
        Ok(line) => line,
        Err(error) => {
            if let Some(error) = frame_error(error) {
                let _ = transport::write_response(&stream, &Response::failure(error));
            }
            return;
        }
    };
    let request = match parse_request(&line) {
        Ok(request) => request,
        Err(error) => {
            let _ = transport::write_response(&stream, &Response::failure(error));
            return;
        }
    };
    let outcome = daemon.dispatch(request);
    let _ = transport::write_response(&stream, &outcome.response);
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
        FrameError::Io(_) => None,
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
