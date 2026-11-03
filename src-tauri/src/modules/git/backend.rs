use crate::modules::canvas::CanvasDiff;
use crate::modules::error::MosaicResult;
use crate::modules::paths::ProjectPath;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub trait GitBackend: Send + Sync {
    fn open_or_init(&self, root: &Path) -> MosaicResult<()>;
    fn status(&self) -> MosaicResult<GitStatus>;
    fn commit(&self, message: &str, author: &Author) -> MosaicResult<CommitInfo>;
    fn log(&self, limit: usize, offset: usize) -> MosaicResult<Vec<CommitInfo>>;
    fn diff(&self, from: &CommitId, to: &CommitId) -> MosaicResult<DiffResult>;
    fn file_history(&self, path: &ProjectPath) -> MosaicResult<Vec<CommitInfo>>;
    fn blame(&self, path: &ProjectPath, range: Option<LineRange>) -> MosaicResult<Vec<BlameLine>>;
    fn checkout_parallel(&self, commit: &CommitId, dest: &Path) -> MosaicResult<()>;
    fn restore(&self, commit: &CommitId) -> MosaicResult<()>;
    fn clone_repo(&self, url: &str, dest: &Path, auth: GitAuth) -> MosaicResult<()>;
    fn push(&self, remote: &str, auth: GitAuth) -> MosaicResult<PushReport>;
    fn pull(&self, remote: &str, auth: GitAuth) -> MosaicResult<PullReport>;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitInfo {
    pub id: CommitId,
    pub short_id: String,
    pub message: String,
    pub author: Author,
    pub timestamp: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Author {
    pub name: String,
    pub email: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GitStatus {
    pub branch: Option<String>,
    pub modified: Vec<ProjectPath>,
    pub added: Vec<ProjectPath>,
    pub deleted: Vec<ProjectPath>,
    pub untracked: Vec<ProjectPath>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiffResult {
    pub files: Vec<FileDiff>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileDiff {
    pub path: ProjectPath,
    pub textual: String,
    pub canvas: Option<CanvasDiff>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BlameLine {
    pub line_number: usize,
    pub commit: CommitId,
    pub author: Author,
    pub timestamp: i64,
    pub content: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineRange {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug)]
pub enum GitAuth {
    SshAgent,
    SshKey { key_path: PathBuf },
    Token { token: String },
    None,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PushReport {
    pub updated: bool,
    pub commits_pushed: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PullReport {
    pub updated: bool,
    pub commits_pulled: usize,
    pub conflicts: Vec<ProjectPath>,
}

pub trait CredentialsProvider: Send + Sync {
    fn load(&self, remote: &str) -> MosaicResult<GitAuth>;
}
