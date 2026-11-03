use crate::modules::fs::Blake3Hash;
use crate::modules::paths::ProjectPath;
use std::sync::Arc;
use tokio::sync::oneshot;

pub enum PersistCommand {
    Write {
        path: ProjectPath,
        content_hash: Blake3Hash,
        snapshot: Arc<String>,
    },
    Rename { from: ProjectPath, to: ProjectPath },
    Delete { path: ProjectPath },
    Flush { ack: oneshot::Sender<crate::modules::error::MosaicResult<()>> },
}

#[derive(Debug)]
pub struct PersistError {
    pub path: Option<ProjectPath>,
    pub kind: PersistErrorKind,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PersistErrorKind {
    WriteFailed,
    DriftDetected,
    Cancelled,
}

#[derive(Clone, Debug)]
pub struct PersistOptions {
    pub verify_on_write: bool,
    pub max_retries: u32,
}

impl Default for PersistOptions {
    fn default() -> Self {
        Self { verify_on_write: true, max_retries: 2 }
    }
}
