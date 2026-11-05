use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Result alias used by every domain module.
pub type MosaicResult<T> = Result<T, MosaicError>;

/// Kind of conflict between the in-memory buffer and the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictKind {
    /// The buffer has unsaved edits and the file changed on disk.
    DirtyVsExternal,
    /// The buffer has unsaved edits and the file was deleted on disk.
    DeletedExternally,
}

/// Closed set of backend errors. Codes (see [`MosaicError::code`]) never change.
#[derive(Debug, Clone, thiserror::Error)]
pub enum MosaicError {
    /// Filesystem failure.
    #[error("I/O error: {message}")]
    Io {
        /// Path involved, when known.
        path: Option<PathBuf>,
        /// Human-readable message.
        message: String,
        /// Underlying `std::io` error kind.
        kind: std::io::ErrorKind,
    },
    /// A path failed validation.
    #[error("invalid path: {reason}")]
    InvalidPath {
        /// Why the path was rejected.
        reason: String,
    },
    /// Canvas metadata is malformed or inconsistent.
    #[error("invalid canvas metadata in {folder:?}: {reason}")]
    InvalidMetadata {
        /// Canvas folder.
        folder: PathBuf,
        /// What is wrong.
        reason: String,
    },
    /// The entity does not exist.
    #[error("not found: {path:?}")]
    NotFound {
        /// Missing path.
        path: PathBuf,
    },
    /// The destination already exists.
    #[error("already exists: {path:?}")]
    AlreadyExists {
        /// Existing path.
        path: PathBuf,
    },
    /// Operation not supported (too large, not UTF-8, read-only...).
    #[error("unsupported: {reason}")]
    Unsupported {
        /// Why it is unsupported.
        reason: String,
    },
    /// Git failure.
    #[error("git error during {operation}: {message}")]
    Git {
        /// Git operation name.
        operation: String,
        /// Failure message.
        message: String,
    },
    /// Buffer/disk conflict.
    #[error("conflict at {path:?}: {kind:?}")]
    Conflict {
        /// Conflicting path.
        path: PathBuf,
        /// Conflict kind.
        kind: ConflictKind,
    },
    /// Directory missing or not a directory.
    #[error("not a project: {path:?}")]
    NotAProject {
        /// Offending path.
        path: PathBuf,
    },
    /// A command needing a project ran without one.
    #[error("no project is open")]
    NoProjectOpen,
    /// Remote operation needs credentials.
    #[error("authentication required for {remote}")]
    AuthRequired {
        /// Remote name or URL.
        remote: String,
    },
    /// Export failure.
    #[error("export failed: {reason}")]
    Export {
        /// Why it failed.
        reason: String,
    },
    /// Unexpected internal failure.
    #[error("internal error: {message}")]
    Internal {
        /// Failure message.
        message: String,
    },
}

impl MosaicError {
    /// Stable machine-readable code sent over IPC.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Io { .. } => "IO",
            Self::InvalidPath { .. } => "INVALID_PATH",
            Self::InvalidMetadata { .. } => "INVALID_METADATA",
            Self::NotFound { .. } => "NOT_FOUND",
            Self::AlreadyExists { .. } => "ALREADY_EXISTS",
            Self::Unsupported { .. } => "UNSUPPORTED",
            Self::Git { .. } => "GIT",
            Self::Conflict { .. } => "CONFLICT",
            Self::NotAProject { .. } => "NOT_A_PROJECT",
            Self::NoProjectOpen => "NO_PROJECT_OPEN",
            Self::AuthRequired { .. } => "AUTH_REQUIRED",
            Self::Export { .. } => "EXPORT",
            Self::Internal { .. } => "INTERNAL",
        }
    }

    /// Builds an [`MosaicError::Io`] from a `std::io::Error`.
    pub fn io_from(path: Option<PathBuf>, e: std::io::Error) -> Self {
        Self::Io {
            path,
            message: e.to_string(),
            kind: e.kind(),
        }
    }

    /// Builds a [`MosaicError::Git`].
    pub fn git(operation: impl Into<String>, message: impl std::fmt::Display) -> Self {
        Self::Git {
            operation: operation.into(),
            message: message.to_string(),
        }
    }

    /// Builds a [`MosaicError::Internal`].
    pub fn internal(message: impl Into<String>) -> Self {
        Self::Internal {
            message: message.into(),
        }
    }

    /// Builds a [`MosaicError::NotFound`].
    pub fn not_found(path: impl Into<PathBuf>) -> Self {
        Self::NotFound { path: path.into() }
    }
}
