use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::ProjectPath;

/// Kind of a tree entry. Serialized as `"File"` / `"Dir"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryKind {
    /// Regular file.
    File,
    /// Directory.
    Dir,
}

/// One node of the project tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    /// Project-relative path.
    pub path: ProjectPath,
    /// File or directory.
    pub kind: EntryKind,
    /// Size in bytes (0 for directories).
    pub size: u64,
    /// Last modification time.
    pub modified: SystemTime,
}
