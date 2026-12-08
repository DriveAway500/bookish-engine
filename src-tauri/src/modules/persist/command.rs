use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tokio::sync::oneshot;

use crate::modules::error::MosaicResult;
use crate::modules::fs::Blake3Hash;
use crate::modules::paths::ProjectPath;

/// Work item for the persistence worker.
#[derive(Debug)]
pub enum PersistCommand {
    /// Write `snapshot` to `path` (atomically, with drift check).
    Write {
        /// Destination.
        path: ProjectPath,
        /// Content to write.
        snapshot: Arc<String>,
        /// Hash of `snapshot`.
        content_hash: Blake3Hash,
        /// Hash the disk is expected to have (`None` = file must not exist yet).
        expected_disk_hash: Option<Blake3Hash>,
    },
    /// Write a new binary file (an imported image). Ordered with the structural
    /// commands and never overwrites: an existing file is an error.
    WriteNew {
        /// Destination.
        path: ProjectPath,
        /// File content.
        bytes: Arc<Vec<u8>>,
    },
    /// Create a directory.
    CreateDir {
        /// Directory to create.
        path: ProjectPath,
    },
    /// Rename a file or folder (never overwrites).
    Rename {
        /// Source.
        from: ProjectPath,
        /// Destination.
        to: ProjectPath,
    },
    /// Move a file or folder to the OS trash.
    Delete {
        /// Target.
        path: ProjectPath,
    },
    /// Drain everything queued before this command, then acknowledge.
    Flush {
        /// Receives the first error since the previous flush, or `Ok`.
        ack: oneshot::Sender<MosaicResult<()>>,
    },
}

/// Receives outcomes from the worker. Must not block.
pub trait PersistCallback: Send + Sync + 'static {
    /// A write reached the disk.
    fn on_saved(&self, path: ProjectPath, hash: Blake3Hash);
    /// An operation failed or was cancelled.
    fn on_error(&self, error: PersistError);
}

/// Failure report.
#[derive(Debug, Clone)]
pub struct PersistError {
    /// Affected path when known.
    pub path: Option<ProjectPath>,
    /// Failure class.
    pub kind: PersistErrorKind,
    /// Human-readable message.
    pub message: String,
}

/// Failure class of a [`PersistError`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PersistErrorKind {
    /// Writing failed after all retries.
    WriteFailed,
    /// The file changed on disk behind our back; nothing was overwritten.
    DriftDetected,
    /// Rename, delete or create-dir failed.
    OperationFailed,
    /// The worker was dropped with writes still pending.
    Cancelled,
}

/// Worker tuning.
#[derive(Debug, Clone)]
pub struct PersistOptions {
    /// Compare the disk hash before overwriting.
    pub verify_on_write: bool,
    /// Retries for `WriteFailed` (not for drift).
    pub max_retries: u32,
    /// Quiet time before a pending write is flushed.
    pub debounce: Duration,
    /// Upper bound a write may be postponed by continuous edits.
    pub max_wait: Duration,
}

impl Default for PersistOptions {
    fn default() -> Self {
        Self {
            verify_on_write: true,
            max_retries: 2,
            debounce: Duration::from_millis(500),
            max_wait: Duration::from_secs(3),
        }
    }
}
