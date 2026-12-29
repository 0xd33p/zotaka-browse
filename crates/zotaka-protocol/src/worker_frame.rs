use std::io::{Read, Write};

use serde::{Serialize, de::DeserializeOwned};

pub const MAX_FRAME_BYTES: usize = 128 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    Io,
    TooLarge,
    Empty,
    Decode,
    Encode,
}

impl FrameError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::Io => "worker transport failed",
            Self::TooLarge => "worker frame exceeds limit",
            Self::Empty => "worker frame is empty",
            Self::Decode => "worker frame could not be decoded",
            Self::Encode => "worker frame could not be encoded",
        }
    }
}

pub fn write_frame<W: Write, T: Serialize>(writer: &mut W, value: &T) -> Result<(), FrameError> {
    let payload = postcard::to_allocvec(value).map_err(|_| FrameError::Encode)?;
    if payload.is_empty() {
        return Err(FrameError::Empty);
    }
    if payload.len() > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge);
    }
    writer
        .write_all(&(payload.len() as u32).to_be_bytes())
        .map_err(|_| FrameError::Io)?;
    writer
        .write_all(&payload)
        .map_err(|_| FrameError::Io)?;
    writer.flush().map_err(|_| FrameError::Io)
}

pub fn read_frame<R: Read, T: DeserializeOwned>(reader: &mut R) -> Result<T, FrameError> {
    let length = read_length(reader)?;
    let mut payload = vec![0u8; length];
    reader
        .read_exact(&mut payload)
        .map_err(|_| FrameError::Io)?;
    postcard::from_bytes(&payload).map_err(|_| FrameError::Decode)
}

fn read_length<R: Read>(reader: &mut R) -> Result<usize, FrameError> {
    let mut header = [0u8; 4];
    reader
        .read_exact(&mut header)
        .map_err(|_| FrameError::Io)?;
    let length = u32::from_be_bytes(header) as usize;
    if length == 0 {
        return Err(FrameError::Empty);
    }
    if length > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge);
    }
    Ok(length)
}
