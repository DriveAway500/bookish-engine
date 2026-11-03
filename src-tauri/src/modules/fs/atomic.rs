use crate::modules::error::{MosaicError, MosaicResult};
use std::io::Write;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Blake3Hash([u8; 32]);

impl Blake3Hash {
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn to_hex(&self) -> String {
        blake3::Hash::from_bytes(self.0).to_hex().to_string()
    }
}

impl std::fmt::Debug for Blake3Hash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Blake3Hash").field(&self.to_hex()).finish()
    }
}

pub fn write_atomic(path: &Path, content: &[u8]) -> MosaicResult<()> {
    let parent = path.parent().ok_or_else(|| MosaicError::internal("destination has no parent directory"))?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)
        .map_err(|error| MosaicError::io_from(Some(parent.to_path_buf()), error))?;
    temporary.write_all(content)
        .map_err(|error| MosaicError::io_from(Some(temporary.path().to_path_buf()), error))?;
    temporary.as_file().sync_all()
        .map_err(|error| MosaicError::io_from(Some(temporary.path().to_path_buf()), error))?;
    temporary.persist(path)
        .map_err(|error| MosaicError::io_from(Some(path.to_path_buf()), error.error))?;

    #[cfg(unix)]
    {
        let directory = std::fs::File::open(parent)
            .map_err(|error| MosaicError::io_from(Some(parent.to_path_buf()), error))?;
        directory.sync_all()
            .map_err(|error| MosaicError::io_from(Some(parent.to_path_buf()), error))?;
    }
    Ok(())
}

pub fn hash_file(path: &Path) -> MosaicResult<Blake3Hash> {
    let file = std::fs::File::open(path)
        .map_err(|error| MosaicError::io_from(Some(path.to_path_buf()), error))?;
    let mut reader = std::io::BufReader::new(file);
    let mut hasher = blake3::Hasher::new();
    std::io::copy(&mut reader, &mut hasher)
        .map_err(|error| MosaicError::io_from(Some(path.to_path_buf()), error))?;
    Ok(Blake3Hash::from_bytes(*hasher.finalize().as_bytes()))
}

pub fn hash_bytes(bytes: &[u8]) -> Blake3Hash {
    Blake3Hash::from_bytes(*blake3::hash(bytes).as_bytes())
}

pub(crate) fn rename_path(from: &Path, to: &Path) -> MosaicResult<()> {
    std::fs::rename(from, to)
        .map_err(|error| MosaicError::io_from(Some(from.to_path_buf()), error))
}

pub(crate) fn remove_path(path: &Path) -> MosaicResult<()> {
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|error| MosaicError::io_from(Some(path.to_path_buf()), error))?;
    if metadata.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
    .map_err(|error| MosaicError::io_from(Some(path.to_path_buf()), error))
}

pub(crate) fn create_dir_all(path: &Path) -> MosaicResult<()> {
    std::fs::create_dir_all(path)
        .map_err(|error| MosaicError::io_from(Some(path.to_path_buf()), error))
}

pub(crate) fn is_dir(path: &Path) -> bool {
    path.is_dir()
}

pub(crate) fn is_file(path: &Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_stable() {
        assert_eq!(
            hash_bytes(b"").to_hex(),
            "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
        );
    }

    #[test]
    fn atomic_write_replaces_complete_content() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file.bin");
        let data = vec![7_u8; 1024 * 1024];
        write_atomic(&path, &data).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), data);
    }
}
