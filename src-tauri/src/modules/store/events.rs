use serde::{Deserialize, Serialize};

use crate::modules::error::ConflictKind;
use crate::modules::paths::ProjectPath;
use crate::modules::persist::PersistErrorKind;

/// What happened to a file outside the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExternalKind {
    /// Content changed on disk.
    Modified,
    /// File appeared on disk.
    Created,
    /// File vanished from disk.
    Removed,
}

/// Events broadcast to the frontend. The `type` discriminator is snake_case to
/// match the TypeScript bridge (`file_saved`, `dirty_changed`, ...).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DomainEvent {
    /// A write reached the disk.
    FileSaved {
        /// Saved file.
        path: ProjectPath,
    },
    /// A save failed or was cancelled.
    SaveFailed {
        /// Affected file when known.
        path: Option<ProjectPath>,
        /// Failure class.
        kind: PersistErrorKind,
        /// Human-readable message.
        message: String,
    },
    /// A file changed behind the app's back and was reconciled silently.
    ExternalChange {
        /// Affected file.
        path: ProjectPath,
        /// What happened.
        kind: ExternalKind,
    },
    /// Unsaved edits collide with the disk; the author must choose.
    Conflict {
        /// Conflicting file.
        path: ProjectPath,
        /// Conflict kind.
        kind: ConflictKind,
    },
    /// Number of files with unsaved changes.
    DirtyChanged {
        /// New count.
        count: usize,
    },
    /// Number of changes not yet committed to Git.
    UncommittedChanged {
        /// New count.
        count: usize,
    },
    /// The tree changed shape; reload it.
    TreeChanged,
}
