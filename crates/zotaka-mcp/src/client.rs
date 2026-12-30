use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use zotaka_protocol::{ErrorCode, ProtocolError, Request, Response};

pub struct Client {
    socket_path: PathBuf,
}

impl Client {
    pub fn new(socket_path: &Path) -> Self {
        Self {
            socket_path: socket_path.to_path_buf(),
        }
    }

    pub fn call(&self, request: &Request) -> Result<Value, ProtocolError> {
        let response = self.send(request)?;
        if response.ok {
            response.result.ok_or_else(|| {
                ProtocolError::new(ErrorCode::Internal, "response is missing result")
            })
        } else {
            Err(response.error.unwrap_or_else(|| {
                ProtocolError::new(ErrorCode::Internal, "response is missing error")
            }))
        }
    }

    fn send(&self, request: &Request) -> Result<Response, ProtocolError> {
        let mut stream = UnixStream::connect(&self.socket_path).map_err(|error| {
            connection_error(format!(
                "cannot connect to daemon at {}: {error}",
                self.socket_path.display()
            ))
        })?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
        let payload = serde_json::to_vec(request).map_err(|error| {
            ProtocolError::new(
                ErrorCode::Internal,
                format!("failed to encode request: {error}"),
            )
        })?;
        stream
            .write_all(&payload)
            .and_then(|()| stream.write_all(b"\n"))
            .and_then(|()| stream.flush())
            .map_err(|error| connection_error(format!("failed to send request: {error}")))?;
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|error| connection_error(format!("failed to read response: {error}")))?;
        if line.trim().is_empty() {
            return Err(connection_error(
                "daemon closed the connection without a response".to_owned(),
            ));
        }
        serde_json::from_str::<Response>(&line).map_err(|error| {
            ProtocolError::new(
                ErrorCode::Internal,
                format!("invalid daemon response: {error}"),
            )
        })
    }
}

fn connection_error(message: String) -> ProtocolError {
    ProtocolError::new(ErrorCode::DaemonUnavailable, message).retryable(true)
}
