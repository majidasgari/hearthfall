//! Save-file format: header magic, version, and a postcard-encoded [`SaveFile`].

use std::fmt;
use std::path::Path;

use hf_sim::{MatchSettings, World};
use serde::{Deserialize, Serialize};

/// First four bytes of every save file.
pub const SAVE_MAGIC: [u8; 4] = *b"HFSV";
/// Current save-file format version.
pub const SAVE_VERSION: u16 = 1;
/// Header length: 4 magic bytes plus a little-endian `u16` version.
const HEADER_LEN: usize = 6;

/// Everything persisted in a `.hfsave` file.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SaveFile {
    pub version: u16,
    pub settings: MatchSettings,
    pub seed: u64,
    pub data_hash: u64,
    pub world: World,
    pub saved_at_tick: u32,
}

/// Typed failures returned by [`read_save`].
#[derive(Debug)]
pub enum SaveError {
    Io(std::io::Error),
    BadMagic,
    Version(u16),
    Corrupt(String),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Io(err) => write!(f, "save io error: {err}"),
            SaveError::BadMagic => write!(f, "save file has bad magic"),
            SaveError::Version(version) => write!(f, "unsupported save version {version}"),
            SaveError::Corrupt(msg) => write!(f, "corrupt save file: {msg}"),
        }
    }
}

impl std::error::Error for SaveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SaveError::Io(err) => Some(err),
            _ => None,
        }
    }
}

/// Writes `save` to `path` as magic + version LE + postcard payload.
pub fn write_save(path: &Path, save: &SaveFile) -> std::io::Result<()> {
    let payload = postcard::to_stdvec(save)
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
    let mut bytes = Vec::with_capacity(HEADER_LEN + payload.len());
    bytes.extend_from_slice(&SAVE_MAGIC);
    bytes.extend_from_slice(&SAVE_VERSION.to_le_bytes());
    bytes.extend_from_slice(&payload);
    std::fs::write(path, bytes)
}

/// Reads and validates a save file from `path`.
pub fn read_save(path: &Path) -> Result<SaveFile, SaveError> {
    let bytes = std::fs::read(path).map_err(SaveError::Io)?;
    if bytes.len() < HEADER_LEN || bytes[..4] != SAVE_MAGIC {
        return Err(SaveError::BadMagic);
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != SAVE_VERSION {
        return Err(SaveError::Version(version));
    }
    let save = postcard::from_bytes::<SaveFile>(&bytes[HEADER_LEN..])
        .map_err(|err| SaveError::Corrupt(err.to_string()))?;
    if save.version != SAVE_VERSION {
        return Err(SaveError::Version(save.version));
    }
    Ok(save)
}
