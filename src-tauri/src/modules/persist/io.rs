use std::path::Path;

use crate::modules::error::MosaicResult;
use crate::modules::fs::{self, Blake3Hash};

/// Disk access used by the worker; replaceable in tests.
pub(crate) trait FileIo: Send + Sync + 'static {
    fn write_atomic(&self, path: &Path, content: &[u8]) -> MosaicResult<()>;
    fn hash_file(&self, path: &Path) -> MosaicResult<Blake3Hash>;
    fn exists(&self, path: &Path) -> bool;
    fn create_dir(&self, path: &Path) -> MosaicResult<()>;
    fn rename_path(&self, from: &Path, to: &Path) -> MosaicResult<()>;
    fn remove_path(&self, path: &Path) -> MosaicResult<()>;
    fn ensure_within_root(&self, root: &Path, target: &Path) -> MosaicResult<()>;
}

/// Production implementation delegating to the `fs` module.
pub(crate) struct RealFs;

impl FileIo for RealFs {
    fn write_atomic(&self, path: &Path, content: &[u8]) -> MosaicResult<()> {
        fs::write_atomic(path, content)
    }
    fn hash_file(&self, path: &Path) -> MosaicResult<Blake3Hash> {
        fs::hash_file(path)
    }
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }
    fn create_dir(&self, path: &Path) -> MosaicResult<()> {
        fs::create_dir(path)
    }
    fn rename_path(&self, from: &Path, to: &Path) -> MosaicResult<()> {
        fs::rename_path(from, to)
    }
    fn remove_path(&self, path: &Path) -> MosaicResult<()> {
        fs::remove_path(path)
    }
    fn ensure_within_root(&self, root: &Path, target: &Path) -> MosaicResult<()> {
        fs::ensure_within_root(root, target)
    }
}
