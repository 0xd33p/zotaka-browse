use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;

use zotaka_protocol::Response;

pub const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

pub enum FrameError {
    Empty,
    TooLarge,
    InvalidUtf8,
    Io,
}

pub fn read_request_line(stream: &UnixStream) -> Result<String, FrameError> {
    let reader_stream = stream.try_clone().map_err(|_| FrameError::Io)?;
    let mut reader = BufReader::new(reader_stream);
    let mut bytes = Vec::new();
    {
        let mut limited = (&mut reader).take((MAX_MESSAGE_BYTES + 2) as u64);
        limited
            .read_until(b'\n', &mut bytes)
            .map_err(|_| FrameError::Io)?;
    }
    if bytes.is_empty() {
        return Err(FrameError::Empty);
    }
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    if bytes.len() > MAX_MESSAGE_BYTES {
        return Err(FrameError::TooLarge);
    }
    String::from_utf8(bytes).map_err(|_| FrameError::InvalidUtf8)
}

pub fn write_response(stream: &UnixStream, response: &Response) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(response).unwrap_or_else(|_| {
        br#"{"ok":false,"error":{"code":"internal","message":"response serialization failed","retryable":false,"session":null,"generation":0}}"#.to_vec()
    });
    bytes.push(b'\n');
    let mut writer = stream;
    writer.write_all(&bytes)?;
    writer.flush()
}
