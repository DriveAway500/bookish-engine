use std::path::PathBuf;

pub type MosaicResult<T> = Result<T, MosaicError>;

#[derive(Debug, thiserror::Error)]
pub enum MosaicError {
    #[error("I/O error: {message}")]
    Io {
        path: Option<PathBuf>,
        message: String,
        kind: std::io::ErrorKind,
    },
    #[error("invalid path: {reason}")]
    InvalidPath { reason: String },
    #[error("invalid canvas metadata in {folder:?}: {reason}")]
    InvalidMetadata { folder: PathBuf, reason: String },
    #[error("git error during {operation}: {message}")]
    Git { operation: String, message: String },
    #[error("conflict at {path:?}: {kind:?}")]
    Conflict { path: PathBuf, kind: ConflictKind },
    #[error("not a project: {path:?}")]
    NotAProject { path: PathBuf },
    #[error("authentication required for {remote}")]
    AuthRequired { remote: String },
    #[error("export failed: {reason}")]
    Export { reason: String },
    #[error("internal error: {message}")]
    Internal { message: String },
}

impl MosaicError {
    pub fn io_from(path: Option<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path,
            message: source.to_string(),
            kind: source.kind(),
        }
    }

    pub fn git(operation: impl Into<String>, source: impl std::fmt::Display) -> Self {
        Self::Git {
            operation: operation.into(),
            message: source.to_string(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::Internal {
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ConflictKind {
    DirtyVsExternal,
    DeletedExternally,
}
