//! Length-prefixed framing for protocol messages.
//!
//! A frame is a `u32` little-endian payload length followed by the postcard
//! serialization of one message. The length counts only the payload bytes and
//! never exceeds [`MAX_FRAME_BYTES`].

use std::fmt;
use std::io::{Read, Write};

/// Largest payload accepted in a single frame (8 MiB).
pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;

/// Everything that can go wrong while framing a message.
#[derive(Debug)]
pub enum FrameError {
    /// The underlying reader or writer failed.
    Io(std::io::Error),
    /// A frame announced or produced a payload larger than [`MAX_FRAME_BYTES`].
    ///
    /// The value is the offending payload length in bytes.
    TooLarge(usize),
    /// The stream ended in the middle of a frame.
    Truncated,
    /// The payload was not valid postcard data for the requested message type.
    Postcard(postcard::Error),
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "frame i/o error: {err}"),
            Self::TooLarge(len) => write!(
                f,
                "frame payload of {len} bytes exceeds the limit of {MAX_FRAME_BYTES} bytes"
            ),
            Self::Truncated => f.write_str("frame ended before it was complete"),
            Self::Postcard(err) => write!(f, "invalid postcard payload: {err}"),
        }
    }
}

impl std::error::Error for FrameError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::Postcard(err) => Some(err),
            Self::TooLarge(_) | Self::Truncated => None,
        }
    }
}

impl From<std::io::Error> for FrameError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<postcard::Error> for FrameError {
    fn from(err: postcard::Error) -> Self {
        Self::Postcard(err)
    }
}

/// Serializes `msg` and returns the complete frame: length prefix plus payload.
///
/// An encoded payload bigger than [`MAX_FRAME_BYTES`] is rejected with
/// [`FrameError::TooLarge`] before the frame buffer is allocated.
pub fn encode_frame<T: serde::Serialize>(msg: &T) -> Result<Vec<u8>, FrameError> {
    let payload = postcard::to_stdvec(msg)?;
    let payload_len = payload.len();
    if payload_len > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge(payload_len));
    }
    let prefix = u32::try_from(payload_len).map_err(|_| FrameError::TooLarge(payload_len))?;
    let mut frame = Vec::with_capacity(4 + payload_len);
    frame.extend_from_slice(&prefix.to_le_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}

/// Decodes one frame from the front of `buf`.
///
/// Returns `Ok(None)` when `buf` does not yet hold a complete frame, including
/// when it holds fewer than four prefix bytes. Otherwise returns the message
/// and the number of bytes consumed (prefix plus payload); any bytes after
/// that belong to the next frame. An oversized prefix is rejected before its
/// payload is awaited or allocated.
pub fn decode_frame<T: serde::de::DeserializeOwned>(
    buf: &[u8],
) -> Result<Option<(T, usize)>, FrameError> {
    let Some(prefix) = buf.first_chunk::<4>() else {
        return Ok(None);
    };
    let payload_len = u32::from_le_bytes(*prefix) as usize;
    if payload_len > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge(payload_len));
    }
    let end = 4 + payload_len;
    if buf.len() < end {
        return Ok(None);
    }
    let message = postcard::from_bytes(&buf[4..end])?;
    Ok(Some((message, end)))
}

/// Reads exactly one frame from `reader`.
///
/// A clean EOF at a frame start, or an EOF in the middle of the prefix or
/// payload, is [`FrameError::Truncated`]. An oversized prefix is rejected
/// before the payload buffer is allocated. Other I/O failures are
/// [`FrameError::Io`].
pub fn read_frame<R: Read, T: serde::de::DeserializeOwned>(
    reader: &mut R,
) -> Result<T, FrameError> {
    let mut prefix = [0u8; 4];
    read_full(reader, &mut prefix)?;
    let payload_len = u32::from_le_bytes(prefix) as usize;
    if payload_len > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge(payload_len));
    }
    let mut payload = vec![0u8; payload_len];
    read_full(reader, &mut payload)?;
    let message = postcard::from_bytes(&payload)?;
    Ok(message)
}

/// Encodes `msg` and writes the whole frame to `writer`.
pub fn write_frame<W: Write, T: serde::Serialize>(
    writer: &mut W,
    msg: &T,
) -> Result<(), FrameError> {
    let frame = encode_frame(msg)?;
    writer.write_all(&frame)?;
    Ok(())
}

/// Fills `buf` from `reader`, reporting a short read as [`FrameError::Truncated`].
fn read_full<R: Read>(reader: &mut R, buf: &mut [u8]) -> Result<(), FrameError> {
    match reader.read_exact(buf) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => Err(FrameError::Truncated),
        Err(err) => Err(FrameError::Io(err)),
    }
}
