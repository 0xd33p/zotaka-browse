use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::de::DeserializeOwned;
use zotaka_protocol::verbs;
use zotaka_protocol::{
    ErrorCode, ObserveResult, ProtocolError, Request, Response, ScreenshotParams, ScreenshotResult,
};

use crate::model::DaemonStatus;

#[derive(Debug, Clone)]
pub struct Client {
    socket_path: PathBuf,
}

impl Client {
    pub fn new(socket_path: PathBuf) -> Self {
        Self { socket_path }
    }

    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    pub fn reachable(&self) -> bool {
        UnixStream::connect(&self.socket_path).is_ok()
    }

    pub fn send(&self, request: &Request) -> Result<Response, ProtocolError> {
        let mut stream = UnixStream::connect(&self.socket_path).map_err(|error| {
            connection_error(format!(
                "cannot connect to daemon at {}: {error}",
                self.socket_path.display()
            ))
        })?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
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

    pub fn result<T: DeserializeOwned>(&self, request: Request) -> Result<T, ProtocolError> {
        self.send(&request)?.into_result()
    }

    pub fn daemon_status(&self) -> Result<DaemonStatus, ProtocolError> {
        self.result(Request::bare(verbs::DAEMON_STATUS))
    }

    pub fn observe(&self, session: &str, since: u64) -> Result<ObserveResult, ProtocolError> {
        self.result(Request::new(
            verbs::OBSERVE,
            Some(session.to_owned()),
            serde_json::json!({ "since": since }),
        ))
    }

    pub fn screenshot(
        &self,
        session: &str,
        highlight_ref: Option<&str>,
    ) -> Result<ScreenshotResult, ProtocolError> {
        let params = ScreenshotParams {
            annotate: false,
            highlight_ref: highlight_ref.map(str::to_owned),
        };
        let value = serde_json::to_value(&params).map_err(|error| {
            ProtocolError::new(
                ErrorCode::Internal,
                format!("failed to encode screenshot params: {error}"),
            )
        })?;
        self.result(Request::new(
            verbs::SCREENSHOT,
            Some(session.to_owned()),
            value,
        ))
    }
}

fn connection_error(message: String) -> ProtocolError {
    ProtocolError::new(ErrorCode::DaemonUnavailable, message).retryable(true)
}
