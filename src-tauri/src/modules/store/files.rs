use crate::modules::fs::{Blake3Hash, Encoding};
use crate::modules::paths::ProjectPath;
use std::time::SystemTime;

#[derive(Clone)]
#[allow(dead_code)]
pub(super) struct FileEntry {
    pub path: ProjectPath,
    pub content: String,
    pub on_disk_hash: Blake3Hash,
    pub content_hash: Blake3Hash,
    pub encoding: Encoding,
    pub modified: SystemTime,
    pub dirty: bool,
}

#[derive(Clone, Debug)]
pub struct FileEntrySnapshot {
    pub path: ProjectPath,
    pub content: String,
    pub on_disk_hash: Blake3Hash,
    pub dirty: bool,
}

impl From<&FileEntry> for FileEntrySnapshot {
    fn from(entry: &FileEntry) -> Self {
        Self {
            path: entry.path.clone(),
            content: entry.content.clone(),
            on_disk_hash: entry.on_disk_hash,
            dirty: entry.dirty,
        }
    }
}
