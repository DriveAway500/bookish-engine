use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use super::atomic::{hash_bytes, Blake3Hash};
use crate::modules::error::{MosaicError, MosaicResult};

/// How a file's bytes were classified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// Strict UTF-8 (BOM and CRLF untouched).
    Utf8,
    /// Not valid UTF-8; decoded lossily. Must never be written back.
    LossyUtf8,
    /// Binary data; `content` is empty. Must never be written back.
    Binary,
}

/// Result of [`read_with_limit`].
#[derive(Debug, Clone)]
pub struct ReadResult {
    /// Decoded text (empty for binary files).
    pub content: String,
    /// Classification.
    pub encoding: Encoding,
    /// Hash over the RAW bytes.
    pub hash: Blake3Hash,
    /// Size in bytes.
    pub size: u64,
    /// Modification time.
    pub modified: SystemTime,
}

fn is_binary(bytes: &[u8]) -> bool {
    let head = bytes.get(..bytes.len().min(8 * 1024)).unwrap_or_default();
    if head.contains(&0) {
        return true;
    }
    if bytes.is_empty() {
        return false;
    }
    let control = bytes
        .iter()
        .filter(|&&b| (b < 0x20 && !matches!(b, b'\t' | b'\n' | b'\r' | 0x0C)) || b == 0x7f)
        .count();
    control * 100 > bytes.len() * 5
}

/// Reads a whole file as raw bytes (follows symlinks, as a user-picked file
/// may be one). Anything over `max_bytes` is `Unsupported`.
pub fn read_bytes_limited(path: &Path, max_bytes: u64) -> MosaicResult<Vec<u8>> {
    let io = |e| MosaicError::io_from(Some(path.to_path_buf()), e);
    let meta = fs::metadata(path).map_err(io)?;
    if !meta.is_file() {
        return Err(MosaicError::Unsupported {
            reason: "path is not a regular file".into(),
        });
    }
    if meta.len() > max_bytes {
        return Err(MosaicError::Unsupported {
            reason: "file exceeds max size".into(),
        });
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    File::open(path)
        .map_err(io)?
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(io)?;
    if bytes.len() as u64 > max_bytes {
        return Err(MosaicError::Unsupported {
            reason: "file exceeds max size".into(),
        });
    }
    Ok(bytes)
}

/// Reads a file up to `max_bytes`, classifying its encoding. The hash is always
/// computed over the raw bytes so a lossless round-trip can be verified.
pub fn read_with_limit(path: &Path, max_bytes: u64) -> MosaicResult<ReadResult> {
    let io = |e| MosaicError::io_from(Some(path.to_path_buf()), e);
    let meta = fs::metadata(path).map_err(io)?;
    if meta.is_dir() {
        return Err(MosaicError::Unsupported {
            reason: "path is a directory".into(),
        });
    }
    if meta.len() > max_bytes {
        return Err(MosaicError::Unsupported {
            reason: "file exceeds max size".into(),
        });
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    File::open(path)
        .map_err(io)?
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(io)?;
    if bytes.len() as u64 > max_bytes {
        return Err(MosaicError::Unsupported {
            reason: "file exceeds max size".into(),
        });
    }
    let hash = hash_bytes(&bytes);
    let size = bytes.len() as u64;
    let modified = meta.modified().unwrap_or(UNIX_EPOCH);
    let (content, encoding) = if is_binary(&bytes) {
        (String::new(), Encoding::Binary)
    } else {
        match String::from_utf8(bytes) {
            Ok(s) => (s, Encoding::Utf8),
            Err(e) => (
                String::from_utf8_lossy(e.as_bytes()).into_owned(),
                Encoding::LossyUtf8,
            ),
        }
    };
    Ok(ReadResult {
        content,
        encoding,
        hash,
        size,
        modified,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_bytes(bytes: &[u8], max: u64) -> MosaicResult<ReadResult> {
        let dir = tempfile::tempdir().expect("tmp");
        let p = dir.path().join("f");
        fs::write(&p, bytes).expect("w");
        read_with_limit(&p, max)
    }

    #[test]
    fn classifies() {
        assert_eq!(read_bytes(b"", 10).expect("r").encoding, Encoding::Utf8);
        let r = read_bytes("olá\r\nmundo".as_bytes(), 100).expect("r");
        assert_eq!(r.encoding, Encoding::Utf8);
        assert_eq!(r.content, "olá\r\nmundo");
        assert_eq!(
            read_bytes(b"a\0b", 10).expect("r").encoding,
            Encoding::Binary
        );
        let lossy = read_bytes(&[b'a', 0xff, b'b'], 10).expect("r");
        assert_eq!(lossy.encoding, Encoding::LossyUtf8);
        assert!(lossy.content.contains('\u{fffd}'));
        let ctrl = vec![1u8; 50];
        assert_eq!(
            read_bytes(&ctrl, 100).expect("r").encoding,
            Encoding::Binary
        );
    }

    #[test]
    fn too_large_is_unsupported() {
        assert!(matches!(
            read_bytes(&[b'a'; 11], 10),
            Err(MosaicError::Unsupported { .. })
        ));
    }

    #[test]
    fn bom_and_crlf_hash_is_over_raw_bytes() {
        let raw = b"\xEF\xBB\xBFline1\r\nline2\r\n";
        let r = read_bytes(raw, 100).expect("r");
        assert_eq!(r.hash, hash_bytes(raw));
        assert_eq!(r.content.as_bytes(), raw);
        assert_eq!(hash_bytes(r.content.as_bytes()), r.hash);
    }
}
