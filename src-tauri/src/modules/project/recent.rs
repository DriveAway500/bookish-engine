use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::fs;

const MAX_RECENT: usize = 20;

/// One remembered project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentEntry {
    /// Absolute path.
    pub path: String,
    /// Display name.
    pub name: String,
    /// Last time it was opened (Unix ms).
    pub last_opened_ms: u64,
}

/// Most-recently-used list, persisted as JSON in the app data directory.
pub struct RecentProjects {
    file: PathBuf,
    lock: Mutex<()>,
}

impl RecentProjects {
    /// Uses `file` as storage (created on first write).
    pub fn new(file: PathBuf) -> Self {
        Self {
            file,
            lock: Mutex::new(()),
        }
    }

    fn read(&self) -> Vec<RecentEntry> {
        std::fs::read(&self.file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default() // missing or corrupt file: start fresh
    }

    fn write(&self, entries: &[RecentEntry]) -> MosaicResult<()> {
        let bytes = serde_json::to_vec_pretty(entries)
            .map_err(|e| MosaicError::internal(format!("recent list: {e}")))?;
        fs::write_atomic(&self.file, &bytes)
    }

    /// Entries, most recent first.
    pub fn list(&self) -> Vec<RecentEntry> {
        let _g = self.lock.lock();
        self.read()
    }

    /// Records that `path` was just opened.
    pub fn touch(&self, path: &Path, name: &str) -> MosaicResult<()> {
        let _g = self.lock.lock();
        let key = path.to_string_lossy().into_owned();
        let mut v = self.read();
        v.retain(|e| e.path != key);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        v.insert(
            0,
            RecentEntry {
                path: key,
                name: name.to_string(),
                last_opened_ms: now,
            },
        );
        v.truncate(MAX_RECENT);
        self.write(&v)
    }

    /// Forgets `path`.
    pub fn remove(&self, path: &str) -> MosaicResult<()> {
        let _g = self.lock.lock();
        let mut v = self.read();
        let before = v.len();
        v.retain(|e| e.path != path);
        if v.len() != before {
            self.write(&v)?;
        }
        Ok(())
    }
}
