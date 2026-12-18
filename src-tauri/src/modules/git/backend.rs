use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::compare::{CompareRequest, Comparison, FileComparison, GitRefs, ResolvedRef};
use crate::modules::canvas::CanvasDiff;
use crate::modules::error::MosaicResult;
use crate::modules::paths::ProjectPath;

/// Commit identifier (hex string on the wire).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CommitId(pub String);

/// Name and email of an author.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Author {
    /// Display name.
    pub name: String,
    /// Email address.
    pub email: String,
}

/// One commit of the history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitInfo {
    /// Full id.
    pub id: CommitId,
    /// Abbreviated id.
    pub short_id: String,
    /// Commit message.
    pub message: String,
    /// Author.
    pub author: Author,
    /// Unix timestamp in seconds.
    pub timestamp: i64,
    /// Parent commits (empty for the root commit, two for a merge).
    pub parents: Vec<CommitId>,
}

/// Working-tree status relative to HEAD.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct GitStatus {
    /// Current branch (`None` when detached).
    pub branch: Option<String>,
    /// Remote-tracking branch of the current branch, e.g. `origin/main`
    /// (`None` when nothing was ever pushed or there is no remote).
    pub upstream: Option<String>,
    /// Local commits not yet on the remote. Without a remote this is 0; with a
    /// remote that has never received the branch it is every local commit.
    pub ahead: usize,
    /// Remote commits not yet merged locally, as of the last fetch/pull.
    pub behind: usize,
    /// Modified tracked files.
    pub modified: Vec<ProjectPath>,
    /// Newly staged files.
    pub added: Vec<ProjectPath>,
    /// Deleted tracked files.
    pub deleted: Vec<ProjectPath>,
    /// Untracked files.
    pub untracked: Vec<ProjectPath>,
}

/// A configured remote with credentials removed from its display URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GitRemote {
    /// Configured remote name.
    pub name: String,
    /// Sanitized URL suitable for display.
    pub url: String,
    /// Whether user information or authentication data was removed.
    pub contains_credentials: bool,
}

/// Repository remotes and the explicit/effective MosaicPlus default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GitRemoteConfig {
    /// All configured remotes.
    pub remotes: Vec<GitRemote>,
    /// Explicit MosaicPlus default, if configured.
    pub explicit_default: Option<String>,
    /// Effective remote, including the legacy `origin` fallback.
    pub effective_default: Option<String>,
    /// Whether the explicit default is absent or points to an existing remote.
    pub default_is_valid: bool,
}

impl GitStatus {
    /// Number of changed paths (what the "not yet versioned" indicator shows).
    pub fn total(&self) -> usize {
        self.modified.len() + self.added.len() + self.deleted.len() + self.untracked.len()
    }
}

/// Diff of one file between two commits.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileDiff {
    /// File path.
    pub path: ProjectPath,
    /// Unified patch (or a note for binary content).
    pub textual: String,
    /// Semantic canvas diff for canvas metadata files.
    pub canvas: Option<CanvasDiff>,
}

/// Diff between two commits.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiffResult {
    /// Changed files.
    pub files: Vec<FileDiff>,
}

/// Authorship of one line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BlameLine {
    /// 1-based line number.
    pub line_number: usize,
    /// Commit that last changed the line.
    pub commit: CommitId,
    /// Author of that commit.
    pub author: Author,
    /// Unix seconds.
    pub timestamp: i64,
    /// Line text.
    pub content: String,
}

/// Inclusive 1-based line range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineRange {
    /// First line.
    pub start: usize,
    /// Last line.
    pub end: usize,
}

/// Result of a push.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PushReport {
    /// Whether anything was sent.
    pub updated: bool,
    /// Commits that were ahead of the remote.
    pub commits_pushed: usize,
}

/// Result of a pull.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PullReport {
    /// Whether the working tree changed.
    pub updated: bool,
    /// Commits brought in.
    pub commits_pulled: usize,
    /// Paths that conflicted (the merge was aborted when non-empty).
    pub conflicts: Vec<ProjectPath>,
}

/// Credentials for a remote operation. Not serializable; `Debug` redacts secrets.
#[derive(Clone)]
pub enum GitAuth {
    /// Use the SSH agent.
    SshAgent,
    /// Use a private key file.
    SshKey {
        /// Path to the private key.
        key_path: std::path::PathBuf,
    },
    /// HTTPS token.
    Token {
        /// The secret token.
        token: String,
    },
    /// No explicit credentials (a provider may still supply some).
    None,
}

impl fmt::Debug for GitAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SshAgent => f.write_str("SshAgent"),
            Self::SshKey { key_path } => f
                .debug_struct("SshKey")
                .field("key_path", key_path)
                .finish(),
            Self::Token { .. } => f
                .debug_struct("Token")
                .field("token", &"<redacted>")
                .finish(),
            Self::None => f.write_str("None"),
        }
    }
}

/// Supplies credentials when the caller passes [`GitAuth::None`].
pub trait CredentialsProvider: Send + Sync {
    /// Loads credentials for `remote`. Called once per remote operation.
    fn load(&self, remote: &str) -> MosaicResult<GitAuth>;
}

/// Replaceable Git implementation (blocking).
pub trait GitBackend: Send + Sync {
    /// Opens the repository at `root`, initializing it (branch `main`) if absent.
    fn open_or_init(&self, root: &Path) -> MosaicResult<()>;
    /// Working-tree status.
    fn status(&self) -> MosaicResult<GitStatus>;
    /// Commits everything (idempotent when nothing changed).
    fn commit(&self, message: &str, author: &Author) -> MosaicResult<CommitInfo>;
    /// Paginated history, newest first.
    fn log(&self, limit: usize, offset: usize) -> MosaicResult<Vec<CommitInfo>>;
    /// Diff between two commits.
    fn diff(&self, from: &CommitId, to: &CommitId) -> MosaicResult<DiffResult>;
    /// Branches, tags and the state of HEAD.
    fn refs(&self) -> MosaicResult<GitRefs>;
    /// Resolves a revision or one of the `@empty`, `@index`, `@workdir` tokens.
    fn resolve_ref(&self, spec: &str) -> MosaicResult<ResolvedRef>;
    /// Every change between two snapshots (commit, empty tree, index, working tree).
    fn compare(&self, request: &CompareRequest) -> MosaicResult<Comparison>;
    /// One file of such a comparison, with its patch text.
    fn compare_file(
        &self,
        request: &CompareRequest,
        path: &ProjectPath,
    ) -> MosaicResult<FileComparison>;
    /// Commits that touched `path`.
    fn file_history(&self, path: &ProjectPath) -> MosaicResult<Vec<CommitInfo>>;
    /// Content of `path` as stored in `commit` (read-only; no checkout).
    fn file_at(&self, commit: &CommitId, path: &ProjectPath) -> MosaicResult<String>;
    /// Line authorship at HEAD.
    fn blame(&self, path: &ProjectPath, range: Option<LineRange>) -> MosaicResult<Vec<BlameLine>>;
    /// Exports a commit's tree into `dest` without touching the main repo.
    fn checkout_parallel(&self, commit: &CommitId, dest: &Path) -> MosaicResult<()>;
    /// Restores the working tree to `commit` (snapshot first; HEAD does not move).
    fn restore(&self, commit: &CommitId) -> MosaicResult<()>;
    /// Lists remotes and resolves the effective MosaicPlus default.
    fn remote_config(&self) -> MosaicResult<GitRemoteConfig>;
    /// Adds a new remote after validating its name and URL.
    fn add_remote(&self, name: &str, url: &str) -> MosaicResult<()>;
    /// Updates an existing remote URL.
    fn set_remote_url(&self, name: &str, url: &str) -> MosaicResult<()>;
    /// Removes a remote and clears a matching explicit default.
    fn remove_remote(&self, name: &str) -> MosaicResult<()>;
    /// Selects an existing remote as the explicit MosaicPlus default.
    fn set_default_remote(&self, name: &str) -> MosaicResult<()>;
    /// Clones `url` into `dest`.
    fn clone_repo(&self, url: &str, dest: &Path, auth: GitAuth) -> MosaicResult<()>;
    /// Pushes the current branch.
    fn push(&self, auth: GitAuth) -> MosaicResult<PushReport>;
    /// Fetches and integrates the remote branch.
    fn pull(&self, auth: GitAuth) -> MosaicResult<PullReport>;
}
