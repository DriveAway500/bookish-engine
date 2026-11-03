use super::{hash_bytes, Blake3Hash};
use crate::modules::error::{MosaicError, MosaicResult};
use std::io::Read;
use std::path::Path;
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Encoding {
    Utf8,
    LossyUtf8,
    Binary,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ReadResult {
    pub content: String,
    pub encoding: Encoding,
    pub hash: Blake3Hash,
    pub size: u64,
    pub modified: SystemTime,
}

pub fn read_with_limit(path: &Path, max_bytes: u64) -> MosaicResult<ReadResult> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| MosaicError::io_from(Some(path.to_path_buf()), error))?;
    if metadata.len() > max_bytes {
        return Err(MosaicError::internal("file exceeds max size"));
    }

    let mut file = std::fs::File::open(path)
        .map_err(|error| MosaicError::io_from(Some(path.to_path_buf()), error))?;
    let mut bytes = Vec::with_capacity(metadata.len().min(usize::MAX as u64) as usize);
    file.by_ref().take(max_bytes.saturating_add(1)).read_to_end(&mut bytes)
        .map_err(|error| MosaicError::io_from(Some(path.to_path_buf()), error))?;
    if bytes.len() as u64 > max_bytes {
        return Err(MosaicError::internal("file exceeds max size"));
    }

    let hash = hash_bytes(&bytes);
    let modified = metadata.modified()
        .map_err(|error| MosaicError::io_from(Some(path.to_path_buf()), error))?;
    let (content, encoding) = if is_binary(&bytes) {
        (String::new(), Encoding::Binary)
    } else {
        match String::from_utf8(bytes.clone()) {
            Ok(text) => (text, Encoding::Utf8),
            Err(_) => (String::from_utf8_lossy(&bytes).into_owned(), Encoding::LossyUtf8),
        }
    };

    Ok(ReadResult { content, encoding, hash, size: bytes.len() as u64, modified })
}

fn is_binary(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let non_printable = bytes.iter().filter(|byte| {
        let value = **byte;
        !(value == b'\n' || value == b'\r' || value == b'\t' || (0x20..=0x7e).contains(&value) || value >= 0x80)
    }).count();
    (non_printable as f64 / bytes.len() as f64) > 0.05
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn file_with(bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample");
        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(bytes).unwrap();
        (dir, path)
    }

    #[test]
    fn detects_text_encodings_and_binary() {
        let (_dir, path) = file_with("hello".as_bytes());
        assert_eq!(read_with_limit(&path, 10).unwrap().encoding, Encoding::Utf8);
        let (_dir, path) = file_with(&[b'a', 0xff, b'b']);
        assert_eq!(read_with_limit(&path, 10).unwrap().encoding, Encoding::LossyUtf8);
        let (_dir, path) = file_with(&[0, 1, 2, 3, 4, b'x']);
        assert_eq!(read_with_limit(&path, 10).unwrap().encoding, Encoding::Binary);
    }

    #[test]
    fn rejects_oversized_files() {
        let (_dir, path) = file_with(b"too large");
        assert!(read_with_limit(&path, 2).is_err());
    }
}
