use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use git2::build::{CheckoutBuilder, RepoBuilder};
use git2::{
    BlameOptions, Commit, Cred, CredentialType, ErrorCode, FetchOptions, IndexAddOption,
    MergeAnalysis, Oid, PushOptions, RemoteCallbacks, Repository, RepositoryInitOptions, Signature,
    Sort, StatusOptions, Tree,
};
use parking_lot::{Mutex, RwLock};

use super::backend::{
    Author, BlameLine, CommitId, CommitInfo, CredentialsProvider, DiffResult, GitAuth, GitBackend,
    GitRemote, GitRemoteConfig, GitStatus, LineRange, PullReport, PushReport,
};
use super::compare::{self, CompareRequest, Comparison, FileComparison, GitRefs, ResolvedRef};
use super::diff::diff_trees;
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::ProjectPath;

const TEMP_EXCLUDE: &str = ".mosaic-tmp-*";
const MAX_AUTH_ATTEMPTS: usize = 2;
const DEFAULT_REMOTE_KEY: &str = "mosaicplus.defaultRemote";

fn g(op: &'static str) -> impl Fn(git2::Error) -> MosaicError {
    move |e| MosaicError::git(op, e.message())
}

fn is_auth_error(e: &git2::Error) -> bool {
    let m = e.message().to_lowercase();
    e.code() == ErrorCode::Auth
        || m.contains("authentication")
        || m.contains("credentials")
        || m.contains("too many redirects")
        || m.contains("401")
        || m.contains("403")
}

fn remote_err(op: &'static str, remote: &str, e: git2::Error) -> MosaicError {
    if is_auth_error(&e) {
        MosaicError::AuthRequired {
            remote: remote.to_string(),
        }
    } else {
        MosaicError::git(
            op,
            format!("remote '{remote}' operation failed; verify its URL, network connectivity, and Git configuration"),
        )
    }
}

/// Git2-based [`GitBackend`]. `git2::Repository` is not `Sync`, so only the
/// root path is stored and the repository is opened per operation.
pub struct Git2Backend {
    root: RwLock<Option<PathBuf>>,
    provider: Option<Arc<dyn CredentialsProvider>>,
    _guard: Mutex<()>,
}

impl Default for Git2Backend {
    fn default() -> Self {
        Self::new()
    }
}

impl Git2Backend {
    /// Backend without a credentials provider.
    pub fn new() -> Self {
        Self {
            root: RwLock::new(None),
            provider: None,
            _guard: Mutex::new(()),
        }
    }

    /// Backend that resolves credentials through `provider` when none are given.
    pub fn with_credentials(provider: Arc<dyn CredentialsProvider>) -> Self {
        Self {
            root: RwLock::new(None),
            provider: Some(provider),
            _guard: Mutex::new(()),
        }
    }

    fn repo(&self, op: &'static str) -> MosaicResult<Repository> {
        let root = self
            .root
            .read()
            .clone()
            .ok_or_else(|| MosaicError::git(op, "repository is not open"))?;
        Repository::open(&root).map_err(g(op))
    }

    fn resolve_auth(&self, remote: &str, auth: GitAuth) -> MosaicResult<GitAuth> {
        match (&auth, &self.provider) {
            (GitAuth::None, Some(p)) => p.load(remote),
            _ => Ok(auth),
        }
    }

    fn callbacks<'a>(auth: GitAuth) -> RemoteCallbacks<'a> {
        let attempts = Cell::new(0usize);
        let mut cb = RemoteCallbacks::new();
        cb.credentials(move |_url, username, allowed| {
            attempts.set(attempts.get() + 1);
            if attempts.get() > MAX_AUTH_ATTEMPTS {
                return Err(git2::Error::from_str("authentication failed"));
            }
            let user = username.unwrap_or("git");
            match &auth {
                GitAuth::Token { token }
                    if allowed.contains(CredentialType::USER_PASS_PLAINTEXT) =>
                {
                    Cred::userpass_plaintext("x-access-token", token)
                }
                GitAuth::SshKey { key_path } if allowed.contains(CredentialType::SSH_KEY) => {
                    Cred::ssh_key(user, None, key_path, None)
                }
                GitAuth::SshAgent if allowed.contains(CredentialType::SSH_KEY) => {
                    Cred::ssh_key_from_agent(user)
                }
                GitAuth::None if allowed.contains(CredentialType::DEFAULT) => Cred::default(),
                _ => Err(git2::Error::from_str(
                    "authentication failed: no usable credentials",
                )),
            }
        });
        cb
    }

    fn signature(repo: &Repository) -> MosaicResult<Signature<'static>> {
        if let Ok(s) = repo.signature() {
            if let (Some(name), Some(email)) = (s.name(), s.email()) {
                if let Ok(sig) = Signature::now(name, email) {
                    return Ok(sig);
                }
            }
        }
        Signature::now("MosaicPlus", "mosaicplus@localhost").map_err(g("signature"))
    }
}
fn commit_info(c: &Commit<'_>) -> CommitInfo {
    let id = c.id().to_string();
    let a = c.author();
    CommitInfo {
        short_id: id.chars().take(7).collect(),
        id: CommitId(id),
        message: c.message().unwrap_or("").trim_end().to_string(),
        author: Author {
            name: a.name().unwrap_or("").to_string(),
            email: a.email().unwrap_or("").to_string(),
        },
        timestamp: c.time().seconds(),
        parents: c.parent_ids().map(|p| CommitId(p.to_string())).collect(),
    }
}

fn parse_oid(op: &'static str, id: &CommitId) -> MosaicResult<Oid> {
    Oid::from_str(&id.0).map_err(|_| MosaicError::git(op, format!("invalid commit id {:?}", id.0)))
}

fn head_commit(repo: &Repository) -> Option<Commit<'_>> {
    repo.head().ok().and_then(|h| h.peel_to_commit().ok())
}

fn branch_name(repo: &Repository) -> Option<String> {
    match repo.head() {
        Ok(h) if h.is_branch() => h.shorthand().map(str::to_owned),
        Ok(_) => None,
        Err(_) => repo
            .find_reference("HEAD")
            .ok()
            .and_then(|r| r.symbolic_target().map(str::to_owned))
            .and_then(|t| t.strip_prefix("refs/heads/").map(str::to_owned)),
    }
}

fn sanitize_remote_url(url: &str) -> (String, bool) {
    let Some(scheme_end) = url.find("://") else {
        if let Some(colon) = url.find(':') {
            let authority = &url[..colon];
            if let Some(at) = authority.rfind('@') {
                return (url[at + 1..].to_string(), true);
            }
        }
        return (url.to_string(), false);
    };

    let authority_start = scheme_end + 3;
    let authority_end = url[authority_start..]
        .find(['/', '?', '#'])
        .map(|offset| authority_start + offset)
        .unwrap_or(url.len());
    let authority = &url[authority_start..authority_end];
    let mut contains_credentials = false;
    let authority = if let Some(at) = authority.rfind('@') {
        contains_credentials = true;
        &authority[at + 1..]
    } else {
        authority
    };
    let mut sanitized = format!("{}{}", &url[..authority_start], authority);
    let remainder = &url[authority_end..];
    if let Some((query, fragment)) = remainder.split_once('#') {
        sanitized.push_str(&sanitize_remote_query(query, &mut contains_credentials));
        if !fragment.is_empty() {
            contains_credentials = true;
            sanitized.push_str("#<redacted>");
        }
    } else {
        sanitized.push_str(&sanitize_remote_query(remainder, &mut contains_credentials));
    }
    (sanitized, contains_credentials)
}

fn sanitize_remote_query(query: &str, was_sanitized: &mut bool) -> String {
    let Some((path, query)) = query.split_once('?') else {
        return query.to_string();
    };
    let sanitized: Vec<String> = query
        .split('&')
        .map(|pair| {
            let (key, _) = pair.split_once('=').unwrap_or((pair, ""));
            let key_lower = key.to_ascii_lowercase();
            if [
                "token",
                "password",
                "passwd",
                "secret",
                "credential",
                "auth",
            ]
            .iter()
            .any(|sensitive| key_lower.contains(sensitive))
            {
                *was_sanitized = true;
                format!("{key}=<redacted>")
            } else {
                pair.to_string()
            }
        })
        .collect();
    format!("{path}?{}", sanitized.join("&"))
}

fn has_sensitive_remote_query(url: &str) -> bool {
    let query = url.split_once('?').map(|(_, query)| query).unwrap_or("");
    query
        .split('#')
        .next()
        .unwrap_or("")
        .split('&')
        .any(|pair| {
            let key = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
            [
                "token",
                "password",
                "passwd",
                "secret",
                "credential",
                "auth",
            ]
            .iter()
            .any(|sensitive| key.contains(sensitive))
        })
}

fn reject_embedded_credentials(url: &str, op: &'static str) -> MosaicResult<()> {
    let has_embedded_credentials = url
        .find("://")
        .and_then(|scheme_end| {
            let start = scheme_end + 3;
            let end = url[start..]
                .find(['/', '?', '#'])
                .map(|offset| start + offset)
                .unwrap_or(url.len());
            let authority = &url[start..end];
            authority.rfind('@').map(|at| {
                let scheme = url[..scheme_end].to_ascii_lowercase();
                let user_info = &authority[..at];
                !scheme.starts_with("ssh") || user_info.contains(':')
            })
        })
        .unwrap_or(false);
    let has_fragment = url
        .split_once('#')
        .is_some_and(|(_, fragment)| !fragment.is_empty());
    if has_embedded_credentials || has_sensitive_remote_query(url) || has_fragment {
        return Err(MosaicError::git(
            op,
            "remote URLs must not contain embedded credentials; configure Git authentication separately",
        ));
    }
    Ok(())
}

fn configured_default_remote(
    repo: &Repository,
    op: &'static str,
) -> MosaicResult<(Option<String>, Option<String>, bool)> {
    let config = repo
        .config()
        .map_err(g(op))?
        .open_level(git2::ConfigLevel::Local)
        .map_err(g(op))?;
    let explicit = match config.get_string(DEFAULT_REMOTE_KEY) {
        Ok(remote) => Some(remote),
        Err(error) if error.code() == ErrorCode::NotFound => None,
        Err(error) => return Err(g(op)(error)),
    };
    if let Some(remote) = explicit.as_deref() {
        let valid = repo.find_remote(remote).is_ok();
        return Ok((explicit.clone(), valid.then(|| remote.to_string()), valid));
    }
    let fallback = repo
        .find_remote("origin")
        .is_ok()
        .then(|| "origin".to_string());
    Ok((None, fallback, true))
}

fn effective_default_remote(repo: &Repository, op: &'static str) -> MosaicResult<String> {
    let (explicit, effective, valid) = configured_default_remote(repo, op)?;
    if !valid {
        return Err(MosaicError::git(
            op,
            format!(
                "configured default remote '{}' does not exist; update Git settings",
                explicit.unwrap_or_default()
            ),
        ));
    }
    effective.ok_or_else(|| {
        MosaicError::git(
            op,
            "no remote is configured; add a remote in Git settings before synchronizing",
        )
    })
}

fn validated_remote_url(url: &str, op: &'static str) -> MosaicResult<()> {
    if url.trim().is_empty() {
        return Err(MosaicError::git(op, "remote URL cannot be empty"));
    }
    reject_embedded_credentials(url, op)?;
    git2::Remote::create_detached(url).map(|_| ()).map_err(|_| {
        MosaicError::git(
            op,
            "invalid remote URL; use HTTPS, SSH/SCP-style, or a local repository path",
        )
    })
}

fn pull_merge_branch(repo: &Repository, branch: &str) -> MosaicResult<String> {
    let config = repo.config().map_err(g("pull"))?;
    let merge_key = format!("branch.{branch}.merge");
    let merge_ref = match config.get_string(&merge_key) {
        Ok(value) => Some(value),
        Err(error) if error.code() == ErrorCode::NotFound => None,
        Err(error) => return Err(g("pull")(error)),
    };
    match merge_ref {
        Some(value) => value
            .strip_prefix("refs/heads/")
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| {
                MosaicError::git(
                    "pull",
                    format!("branch merge target '{value}' is not a usable refs/heads target"),
                )
            }),
        None if !branch.is_empty() => Ok(branch.to_string()),
        None => Err(MosaicError::git(
            "pull",
            "no deterministic remote merge target is configured for the current branch",
        )),
    }
}

/// `(upstream name, ahead, behind)` of the current branch. Purely local: it
/// reads the remote-tracking ref, so `behind` is as of the last fetch.
fn sync_state(repo: &Repository) -> (Option<String>, usize, usize) {
    let remotes = match repo.remotes() {
        Ok(r) => r,
        Err(_) => return (None, 0, 0),
    };
    let first = remotes.iter().flatten().next().map(str::to_owned);
    if first.is_none() {
        return (None, 0, 0);
    }
    let (branch, head) = match (branch_name(repo), head_commit(repo)) {
        (Some(b), Some(h)) => (b, h),
        _ => return (None, 0, 0), // detached or no commits yet
    };
    // Configured upstream wins; otherwise `origin`, otherwise the first remote.
    let configured = repo
        .find_branch(&branch, git2::BranchType::Local)
        .ok()
        .and_then(|b| b.upstream().ok())
        .and_then(|u| u.get().name().map(str::to_owned));
    let remote_name = if repo.find_remote("origin").is_ok() {
        "origin".to_string()
    } else {
        first.unwrap_or_default()
    };
    let tracking_ref = configured
        .clone()
        .unwrap_or_else(|| format!("refs/remotes/{remote_name}/{branch}"));
    match repo
        .find_reference(&tracking_ref)
        .ok()
        .and_then(|r| r.target())
    {
        Some(theirs) => {
            let (ahead, behind) = repo.graph_ahead_behind(head.id(), theirs).unwrap_or((0, 0));
            let short = tracking_ref
                .strip_prefix("refs/remotes/")
                .unwrap_or(&tracking_ref);
            (Some(short.to_string()), ahead, behind)
        }
        None => (None, count_range(repo, head.id(), None), 0),
    }
}

fn ensure_exclude(repo: &Repository) {
    let file = repo.path().join("info").join("exclude");
    let current = std::fs::read_to_string(&file).unwrap_or_default();
    if current.lines().any(|l| l.trim() == TEMP_EXCLUDE) {
        return;
    }
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut next = current;
    if !next.is_empty() && !next.ends_with('\n') {
        next.push('\n');
    }
    next.push_str(TEMP_EXCLUDE);
    next.push('\n');
    let _ = std::fs::write(&file, next);
}

fn stage_all(repo: &Repository) -> Result<git2::Index, git2::Error> {
    let mut index = repo.index()?;
    index.add_all(["*"].iter(), IndexAddOption::DEFAULT, None)?;
    index.update_all(["*"].iter(), None)?;
    Ok(index)
}

fn count_range(repo: &Repository, tip: Oid, hide: Option<Oid>) -> usize {
    let mut walk = match repo.revwalk() {
        Ok(w) => w,
        Err(_) => return 0,
    };
    if walk.push(tip).is_err() {
        return 0;
    }
    if let Some(h) = hide {
        let _ = walk.hide(h);
    }
    walk.count()
}

impl GitBackend for Git2Backend {
    fn open_or_init(&self, root: &Path) -> MosaicResult<()> {
        let repo = match Repository::open(root) {
            Ok(r) => r,
            Err(_) => {
                Repository::init_opts(root, RepositoryInitOptions::new().initial_head("main"))
                    .map_err(g("init"))?
            }
        };
        ensure_exclude(&repo);
        *self.root.write() = Some(root.to_path_buf());
        Ok(())
    }

    fn status(&self) -> MosaicResult<GitStatus> {
        let repo = self.repo("status")?;
        let mut opts = StatusOptions::new();
        opts.include_untracked(true)
            .recurse_untracked_dirs(true)
            .include_ignored(false);
        let statuses = repo.statuses(Some(&mut opts)).map_err(g("status"))?;
        let (upstream, ahead, behind) = sync_state(&repo);
        let mut out = GitStatus {
            branch: branch_name(&repo),
            upstream,
            ahead,
            behind,
            ..GitStatus::default()
        };
        for entry in statuses.iter() {
            let path = match entry.path().and_then(|p| ProjectPath::new(p).ok()) {
                Some(p) => p,
                None => continue,
            };
            let s = entry.status();
            if s.is_ignored() || s.is_empty() {
                continue;
            }
            if s.is_index_deleted() || s.is_wt_deleted() {
                out.deleted.push(path);
            } else if s.is_index_new() {
                out.added.push(path);
            } else if s.is_wt_new() {
                out.untracked.push(path);
            } else {
                out.modified.push(path);
            }
        }
        Ok(out)
    }

    fn commit(&self, message: &str, author: &Author) -> MosaicResult<CommitInfo> {
        if message.trim().is_empty() {
            return Err(MosaicError::git("commit", "commit message is empty"));
        }
        let repo = self.repo("commit")?;
        let mut index = stage_all(&repo).map_err(g("commit"))?;
        index.write().map_err(g("commit"))?;
        let tree_id = index.write_tree().map_err(g("commit"))?;
        let tree = repo.find_tree(tree_id).map_err(g("commit"))?;
        let parent = head_commit(&repo);
        match &parent {
            Some(p) if p.tree_id() == tree_id => return Ok(commit_info(p)),
            None if tree.is_empty() => {
                return Err(MosaicError::git("commit", "nothing to commit"));
            }
            _ => {}
        }
        let sig = Signature::now(&author.name, &author.email).map_err(g("commit"))?;
        let parents: Vec<&Commit<'_>> = parent.iter().collect();
        let oid = repo
            .commit(Some("HEAD"), &sig, &sig, message, &tree, &parents)
            .map_err(g("commit"))?;
        let c = repo.find_commit(oid).map_err(g("commit"))?;
        Ok(commit_info(&c))
    }

    fn log(&self, limit: usize, offset: usize) -> MosaicResult<Vec<CommitInfo>> {
        let repo = self.repo("log")?;
        let mut walk = repo.revwalk().map_err(g("log"))?;
        if walk.push_head().is_err() {
            return Ok(Vec::new()); // unborn branch
        }
        walk.set_sorting(Sort::TIME).map_err(g("log"))?;
        let mut out = Vec::new();
        for oid in walk.skip(offset).take(limit) {
            let oid = oid.map_err(g("log"))?;
            out.push(commit_info(&repo.find_commit(oid).map_err(g("log"))?));
        }
        Ok(out)
    }

    fn diff(&self, from: &CommitId, to: &CommitId) -> MosaicResult<DiffResult> {
        let repo = self.repo("diff")?;
        let tree_of = |id: &CommitId| -> MosaicResult<Tree<'_>> {
            repo.find_commit(parse_oid("diff", id)?)
                .and_then(|c| c.tree())
                .map_err(g("diff"))
        };
        let (a, b) = (tree_of(from)?, tree_of(to)?);
        diff_trees(&repo, &a, &b)
    }

    fn refs(&self) -> MosaicResult<GitRefs> {
        compare::refs(&self.repo("refs")?)
    }

    fn resolve_ref(&self, spec: &str) -> MosaicResult<ResolvedRef> {
        compare::resolve_ref(&self.repo("resolve_ref")?, spec)
    }

    fn compare(&self, request: &CompareRequest) -> MosaicResult<Comparison> {
        compare::compare(&self.repo("compare")?, request)
    }

    fn compare_file(
        &self,
        request: &CompareRequest,
        path: &ProjectPath,
    ) -> MosaicResult<FileComparison> {
        compare::compare_file(
            &self.repo("compare_file")?,
            request,
            &path.to_string_lossy(),
        )
    }

    fn file_history(&self, path: &ProjectPath) -> MosaicResult<Vec<CommitInfo>> {
        let repo = self.repo("file_history")?;
        let mut walk = repo.revwalk().map_err(g("file_history"))?;
        if walk.push_head().is_err() {
            return Ok(Vec::new());
        }
        walk.set_sorting(Sort::TIME).map_err(g("file_history"))?;
        let p = path.as_path();
        let id_in = |c: &Commit<'_>| {
            c.tree()
                .ok()
                .and_then(|t| t.get_path(p).ok())
                .map(|e| e.id())
        };
        let mut out = Vec::new();
        for oid in walk {
            let c = repo
                .find_commit(oid.map_err(g("file_history"))?)
                .map_err(g("file_history"))?;
            let here = id_in(&c);
            if here.is_none() && c.parent_count() == 0 {
                continue;
            }
            let before = c.parent(0).ok().and_then(|par| id_in(&par));
            if here != before {
                out.push(commit_info(&c));
            }
        }
        Ok(out)
    }

    fn file_at(&self, commit: &CommitId, path: &ProjectPath) -> MosaicResult<String> {
        let repo = self.repo("file_at")?;
        let tree = repo
            .find_commit(parse_oid("file_at", commit)?)
            .and_then(|c| c.tree())
            .map_err(g("file_at"))?;
        let entry = tree
            .get_path(path.as_path())
            .map_err(|_| MosaicError::not_found(path.as_path()))?;
        let blob = repo
            .find_blob(entry.id())
            .map_err(|_| MosaicError::not_found(path.as_path()))?;
        if blob.content().contains(&0) {
            return Err(MosaicError::Unsupported {
                reason: format!("{path} is a binary file"),
            });
        }
        Ok(String::from_utf8_lossy(blob.content()).into_owned())
    }

    fn blame(&self, path: &ProjectPath, range: Option<LineRange>) -> MosaicResult<Vec<BlameLine>> {
        let repo = self.repo("blame")?;
        let head = head_commit(&repo).ok_or_else(|| MosaicError::git("blame", "no commits yet"))?;
        let entry = head
            .tree()
            .and_then(|t| t.get_path(path.as_path()))
            .map_err(|_| MosaicError::not_found(path.as_path()))?;
        let blob = repo.find_blob(entry.id()).map_err(g("blame"))?;
        let text = String::from_utf8_lossy(blob.content()).into_owned();
        let lines: Vec<&str> = text.lines().collect();
        if lines.is_empty() {
            return Ok(Vec::new());
        }
        let (start, end) = match range {
            Some(r) => (r.start.max(1), r.end.min(lines.len())),
            None => (1, lines.len()),
        };
        if start > end {
            return Ok(Vec::new());
        }
        let mut opts = BlameOptions::new();
        opts.min_line(start).max_line(end);
        let blame = repo
            .blame_file(path.as_path(), Some(&mut opts))
            .map_err(g("blame"))?;
        let mut out = Vec::new();
        for n in start..=end {
            let hunk = match blame.get_line(n) {
                Some(h) => h,
                None => continue,
            };
            let sig = hunk.final_signature();
            out.push(BlameLine {
                line_number: n,
                commit: CommitId(hunk.final_commit_id().to_string()),
                author: Author {
                    name: sig.name().unwrap_or("").to_string(),
                    email: sig.email().unwrap_or("").to_string(),
                },
                timestamp: sig.when().seconds(),
                content: lines.get(n - 1).copied().unwrap_or("").to_string(),
            });
        }
        Ok(out)
    }

    fn checkout_parallel(&self, commit: &CommitId, dest: &Path) -> MosaicResult<()> {
        let repo = self.repo("checkout_parallel")?;
        if dest.exists() {
            let empty = std::fs::read_dir(dest)
                .map(|mut d| d.next().is_none())
                .unwrap_or(false);
            if !empty {
                return Err(MosaicError::AlreadyExists {
                    path: dest.to_path_buf(),
                });
            }
        }
        let tree = repo
            .find_commit(parse_oid("checkout_parallel", commit)?)
            .and_then(|c| c.tree())
            .map_err(g("checkout_parallel"))?;
        std::fs::create_dir_all(dest)
            .map_err(|e| MosaicError::io_from(Some(dest.to_path_buf()), e))?;
        let mut cb = CheckoutBuilder::new();
        cb.force()
            .recreate_missing(true)
            .update_index(false)
            .target_dir(dest);
        repo.checkout_tree(tree.as_object(), Some(&mut cb))
            .map_err(g("checkout_parallel"))
    }

    fn restore(&self, commit: &CommitId) -> MosaicResult<()> {
        let repo = self.repo("restore")?;
        let target = repo
            .find_commit(parse_oid("restore", commit)?)
            .map_err(g("restore"))?;
        let target_tree = target.tree().map_err(g("restore"))?;

        // 1. Safety snapshot of the working tree. Only objects and a ref are
        //    written; HEAD, the branch and the on-disk index stay untouched.
        let mut snap_index = stage_all(&repo).map_err(g("restore"))?;
        let snap_tree_id = snap_index.write_tree().map_err(g("restore"))?;
        // `stage_all` only changed the in-memory index; drop that so the
        // checkout below does not treat untracked files as tracked.
        snap_index.read(true).map_err(g("restore"))?;
        let snap_tree = repo.find_tree(snap_tree_id).map_err(g("restore"))?;
        let sig = Self::signature(&repo)?;
        let parent = head_commit(&repo);
        let parents: Vec<&Commit<'_>> = parent.iter().collect();
        let snap = repo
            .commit(
                None,
                &sig,
                &sig,
                "mosaic: pre-restore snapshot",
                &snap_tree,
                &parents,
            )
            .map_err(g("restore"))?;
        let ts = sig.when().seconds();
        let mut name = format!("refs/mosaic/pre-restore/{ts}");
        let mut n = 1;
        while repo.find_reference(&name).is_ok() {
            name = format!("refs/mosaic/pre-restore/{ts}-{n}");
            n += 1;
        }
        repo.reference(&name, snap, false, "mosaic pre-restore snapshot")
            .map_err(g("restore"))?;

        // 2. Force the working tree (and index) to the target tree.
        let mut cb = CheckoutBuilder::new();
        cb.force().remove_untracked(false).recreate_missing(true);
        repo.checkout_tree(target_tree.as_object(), Some(&mut cb))
            .map_err(g("restore"))?;

        // Tracked files absent from the target must go (checkout may keep
        // files that were only in the index).
        if let Some(head) = head_commit(&repo) {
            if let Ok(old_tree) = head.tree() {
                let root = repo.workdir().map(Path::to_path_buf);
                let mut stale = Vec::new();
                let _ = old_tree.walk(git2::TreeWalkMode::PreOrder, |dir, entry| {
                    if entry.kind() == Some(git2::ObjectType::Blob) {
                        if let Some(name) = entry.name() {
                            let rel = format!("{dir}{name}");
                            if target_tree.get_path(Path::new(&rel)).is_err() {
                                stale.push(rel);
                            }
                        }
                    }
                    git2::TreeWalkResult::Ok
                });
                if let Some(root) = root {
                    for rel in stale {
                        let _ = std::fs::remove_file(root.join(&rel));
                    }
                }
            }
        }
        // Make the index mirror the target tree too (removing stale entries).
        let mut index = repo.index().map_err(g("restore"))?;
        index.read_tree(&target_tree).map_err(g("restore"))?;
        index.write().map_err(g("restore"))?;
        Ok(())
    }

    fn remote_config(&self) -> MosaicResult<GitRemoteConfig> {
        let repo = self.repo("git remotes")?;
        let names = repo.remotes().map_err(g("git remotes"))?;
        let mut remotes = Vec::with_capacity(names.len());
        for name in names.iter().flatten() {
            let remote = repo.find_remote(name).map_err(g("git remotes"))?;
            let (url, contains_credentials) = sanitize_remote_url(remote.url().unwrap_or_default());
            remotes.push(GitRemote {
                name: name.to_string(),
                url,
                contains_credentials,
            });
        }
        let (explicit_default, effective_default, default_is_valid) =
            configured_default_remote(&repo, "git remotes")?;
        Ok(GitRemoteConfig {
            remotes,
            explicit_default,
            effective_default,
            default_is_valid,
        })
    }

    fn add_remote(&self, name: &str, url: &str) -> MosaicResult<()> {
        let repo = self.repo("add remote")?;
        if !git2::Remote::is_valid_name(name) {
            return Err(MosaicError::git("add remote", "invalid remote name"));
        }
        validated_remote_url(url, "add remote")?;
        if repo.find_remote(name).is_ok() {
            return Err(MosaicError::git(
                "add remote",
                format!("remote '{name}' already exists"),
            ));
        }
        repo.remote(name, url).map_err(g("add remote"))?;
        Ok(())
    }

    fn set_remote_url(&self, name: &str, url: &str) -> MosaicResult<()> {
        let repo = self.repo("update remote")?;
        if repo.find_remote(name).is_err() {
            return Err(MosaicError::git(
                "update remote",
                format!("remote '{name}' does not exist"),
            ));
        }
        validated_remote_url(url, "update remote")?;
        repo.remote_set_url(name, url).map_err(g("update remote"))
    }

    fn remove_remote(&self, name: &str) -> MosaicResult<()> {
        let repo = self.repo("remove remote")?;
        if repo.find_remote(name).is_err() {
            return Err(MosaicError::git(
                "remove remote",
                format!("remote '{name}' does not exist"),
            ));
        }
        repo.remote_delete(name).map_err(g("remove remote"))?;
        let mut config = repo
            .config()
            .map_err(g("remove remote"))?
            .open_level(git2::ConfigLevel::Local)
            .map_err(g("remove remote"))?;
        match config.get_string(DEFAULT_REMOTE_KEY) {
            Ok(default) if default == name => {
                config
                    .remove(DEFAULT_REMOTE_KEY)
                    .map_err(g("remove remote"))?;
            }
            Ok(_) => {}
            Err(error) if error.code() == ErrorCode::NotFound => {}
            Err(error) => return Err(g("remove remote")(error)),
        }
        Ok(())
    }

    fn set_default_remote(&self, name: &str) -> MosaicResult<()> {
        let repo = self.repo("set default remote")?;
        if repo.find_remote(name).is_err() {
            return Err(MosaicError::git(
                "set default remote",
                format!("remote '{name}' does not exist"),
            ));
        }
        repo.config()
            .map_err(g("set default remote"))?
            .open_level(git2::ConfigLevel::Local)
            .map_err(g("set default remote"))?
            .set_str(DEFAULT_REMOTE_KEY, name)
            .map_err(g("set default remote"))
    }

    fn clone_repo(&self, url: &str, dest: &Path, auth: GitAuth) -> MosaicResult<()> {
        reject_embedded_credentials(url, "clone")?;
        let auth = self.resolve_auth(url, auth)?;
        let mut fo = FetchOptions::new();
        fo.remote_callbacks(Self::callbacks(auth));
        let repo = RepoBuilder::new()
            .fetch_options(fo)
            .clone(url, dest)
            .map_err(|e| remote_err("clone", url, e))?;
        ensure_exclude(&repo);
        Ok(())
    }

    fn push(&self, auth: GitAuth) -> MosaicResult<PushReport> {
        let repo = self.repo("push")?;
        let remote_name = effective_default_remote(&repo, "push")?;
        let auth = self.resolve_auth(&remote_name, auth)?;
        let branch =
            branch_name(&repo).ok_or_else(|| MosaicError::git("push", "no current branch"))?;
        let head =
            head_commit(&repo).ok_or_else(|| MosaicError::git("push", "nothing to push yet"))?;
        let mut remote = repo
            .find_remote(&remote_name)
            .map_err(|_| MosaicError::git("push", format!("no such remote: {remote_name}")))?;

        let tracking = repo
            .find_reference(&format!("refs/remotes/{remote_name}/{branch}"))
            .ok()
            .and_then(|r| r.target());
        let ahead = match tracking {
            Some(t) => repo
                .graph_ahead_behind(head.id(), t)
                .map(|(a, _)| a)
                .unwrap_or(0),
            None => count_range(&repo, head.id(), None),
        };

        let rejected: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
        let mut cb = Self::callbacks(auth);
        cb.push_update_reference(|refname, status| {
            if let Some(msg) = status {
                *rejected.borrow_mut() = Some(format!("{refname}: {msg}"));
            }
            Ok(())
        });
        let spec = format!("refs/heads/{branch}:refs/heads/{branch}");
        {
            let mut po = PushOptions::new();
            po.remote_callbacks(cb);
            remote
                .push(&[spec.as_str()], Some(&mut po))
                .map_err(|e| remote_err("push", &remote_name, e))?;
        }
        if let Some(msg) = rejected.borrow_mut().take() {
            return Err(MosaicError::git(
                "push",
                format!("rejected by remote ({msg})"),
            ));
        }
        Ok(PushReport {
            updated: ahead > 0,
            commits_pushed: ahead,
        })
    }

    fn pull(&self, auth: GitAuth) -> MosaicResult<PullReport> {
        let dirty = self.status()?;
        if dirty.total() > 0 {
            return Err(MosaicError::git(
                "pull",
                "you have uncommitted changes; commit them before pulling",
            ));
        }
        let repo = self.repo("pull")?;
        let remote_name = effective_default_remote(&repo, "pull")?;
        let auth = self.resolve_auth(&remote_name, auth)?;
        let branch =
            branch_name(&repo).ok_or_else(|| MosaicError::git("pull", "no current branch"))?;
        let merge_branch = pull_merge_branch(&repo, &branch)?;
        let mut remote = repo
            .find_remote(&remote_name)
            .map_err(|_| MosaicError::git("pull", format!("no such remote: {remote_name}")))?;
        let tracking = format!("refs/remotes/{remote_name}/{merge_branch}");
        let spec = format!("+refs/heads/{merge_branch}:{tracking}");
        let mut fo = FetchOptions::new();
        fo.remote_callbacks(Self::callbacks(auth));
        remote
            .fetch(&[spec.as_str()], Some(&mut fo), None)
            .map_err(|e| remote_err("pull", &remote_name, e))?;

        let their_oid = match repo.find_reference(&tracking).ok().and_then(|r| r.target()) {
            Some(o) => o,
            None => {
                return Ok(PullReport {
                    updated: false,
                    commits_pulled: 0,
                    conflicts: vec![],
                })
            }
        };
        let annotated = repo.find_annotated_commit(their_oid).map_err(g("pull"))?;
        let (analysis, _) = repo.merge_analysis(&[&annotated]).map_err(g("pull"))?;
        let local = head_commit(&repo);

        if analysis.contains(MergeAnalysis::ANALYSIS_UP_TO_DATE) {
            return Ok(PullReport {
                updated: false,
                commits_pulled: 0,
                conflicts: vec![],
            });
        }
        if analysis.contains(MergeAnalysis::ANALYSIS_UNBORN)
            || analysis.contains(MergeAnalysis::ANALYSIS_FASTFORWARD)
        {
            let pulled = count_range(&repo, their_oid, local.as_ref().map(Commit::id));
            let refname = format!("refs/heads/{branch}");
            repo.reference(&refname, their_oid, true, "mosaic pull: fast-forward")
                .map_err(g("pull"))?;
            repo.set_head(&refname).map_err(g("pull"))?;
            let mut cb = CheckoutBuilder::new();
            cb.force();
            repo.checkout_head(Some(&mut cb)).map_err(g("pull"))?;
            return Ok(PullReport {
                updated: true,
                commits_pulled: pulled,
                conflicts: vec![],
            });
        }
        let local =
            local.ok_or_else(|| MosaicError::git("pull", "no local commit to merge into"))?;

        let mut cb = CheckoutBuilder::new();
        cb.safe();
        repo.merge(&[&annotated], None, Some(&mut cb))
            .map_err(g("pull"))?;
        let mut index = repo.index().map_err(g("pull"))?;
        if index.has_conflicts() {
            let mut conflicts: Vec<ProjectPath> = Vec::new();
            if let Ok(iter) = index.conflicts() {
                for c in iter.flatten() {
                    let entry = c.our.as_ref().or(c.their.as_ref()).or(c.ancestor.as_ref());
                    if let Some(e) = entry {
                        if let Ok(p) = ProjectPath::new(String::from_utf8_lossy(&e.path).as_ref()) {
                            if !conflicts.contains(&p) {
                                conflicts.push(p);
                            }
                        }
                    }
                }
            }
            // Never leave the repository mid-merge.
            repo.cleanup_state().map_err(g("pull"))?;
            let mut reset = CheckoutBuilder::new();
            reset.force().remove_untracked(false);
            repo.checkout_head(Some(&mut reset)).map_err(g("pull"))?;
            conflicts.sort();
            return Ok(PullReport {
                updated: false,
                commits_pulled: 0,
                conflicts,
            });
        }
        let tree_id = index.write_tree().map_err(g("pull"))?;
        index.write().map_err(g("pull"))?;
        let tree = repo.find_tree(tree_id).map_err(g("pull"))?;
        let theirs = repo.find_commit(their_oid).map_err(g("pull"))?;
        let sig = Self::signature(&repo)?;
        let msg = format!("Merge branch '{branch}' of {remote_name}");
        repo.commit(Some("HEAD"), &sig, &sig, &msg, &tree, &[&local, &theirs])
            .map_err(g("pull"))?;
        repo.cleanup_state().map_err(g("pull"))?;
        let pulled = count_range(&repo, their_oid, Some(local.id()));
        Ok(PullReport {
            updated: true,
            commits_pulled: pulled,
            conflicts: vec![],
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::modules::paths::ProjectPath;

    fn author() -> Author {
        Author {
            name: "Ana".into(),
            email: "ana@example.com".into(),
        }
    }

    fn init() -> (tempfile::TempDir, Git2Backend) {
        let dir = tempfile::tempdir().expect("tmp");
        let git = Git2Backend::new();
        git.open_or_init(dir.path()).expect("init");
        (dir, git)
    }

    fn put(dir: &Path, rel: &str, content: &str) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
        std::fs::write(p, content).expect("write");
    }

    fn pp(s: &str) -> ProjectPath {
        ProjectPath::new(s).expect("path")
    }

    #[test]
    fn init_untracked_commit_clean_log() {
        let (dir, git) = init();
        assert_eq!(git.status().expect("s").branch.as_deref(), Some("main"));
        assert!(git.log(10, 0).expect("log").is_empty());
        assert!(matches!(
            git.commit("empty", &author()),
            Err(MosaicError::Git { .. })
        ));
        put(dir.path(), "a.md", "hello");
        put(dir.path(), "sub/b.md", "world");
        let s = git.status().expect("s");
        assert_eq!(s.untracked.len(), 2);
        assert_eq!(s.total(), 2);
        let c = git.commit("first", &author()).expect("commit");
        assert_eq!(c.message, "first");
        assert_eq!(c.author, author());
        assert_eq!(c.short_id.len(), 7);
        assert_eq!(git.status().expect("s").total(), 0);
        let log = git.log(10, 0).expect("log");
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].id, c.id);
        assert!(git.log(10, 1).expect("log").is_empty());
        assert!(matches!(
            git.commit("  ", &author()),
            Err(MosaicError::Git { .. })
        ));
    }

    #[test]
    fn commit_with_nothing_is_idempotent_and_stages_deletions() {
        let (dir, git) = init();
        put(dir.path(), "a.md", "x");
        put(dir.path(), "b.md", "y");
        let c1 = git.commit("one", &author()).expect("c1");
        assert_eq!(git.commit("again", &author()).expect("again").id, c1.id);
        assert_eq!(git.log(10, 0).expect("log").len(), 1);
        std::fs::remove_file(dir.path().join("b.md")).expect("rm");
        put(dir.path(), "a.md", "changed");
        let s = git.status().expect("s");
        assert_eq!((s.modified.len(), s.deleted.len()), (1, 1));
        let c2 = git.commit("two", &author()).expect("c2");
        assert_ne!(c2.id, c1.id);
        let d = git.diff(&c1.id, &c2.id).expect("diff");
        assert_eq!(d.files.len(), 2);
    }

    #[test]
    fn temp_files_are_excluded_without_touching_gitignore() {
        let (dir, git) = init();
        put(dir.path(), ".mosaic-tmp-abc", "tmp");
        put(dir.path(), "a.md", "x");
        assert_eq!(git.status().expect("s").untracked, vec![pp("a.md")]);
        assert!(!dir.path().join(".gitignore").exists());
        let exclude = std::fs::read_to_string(dir.path().join(".git/info/exclude")).expect("ex");
        assert!(exclude.contains(".mosaic-tmp-*"));
        git.open_or_init(dir.path()).expect("reopen");
        let again = std::fs::read_to_string(dir.path().join(".git/info/exclude")).expect("ex");
        assert_eq!(
            again.matches(".mosaic-tmp-*").count(),
            1,
            "no duplicate rule"
        );
    }

    const CANVAS_FILE: &str = ".mosaicplus/canvases/chars/.canvas.json";
    const CANVAS_A: &str = r#"{"schemaVersion":1,"pieces":{"a.md":{"x":0,"y":0,"w":10,"h":10,"collapsed":false}},"connections":[],"viewState":{"panX":0,"panY":0,"zoom":1}}"#;
    const CANVAS_B: &str = r#"{"schemaVersion":1,"pieces":{"a.md":{"x":50,"y":0,"w":10,"h":10,"collapsed":false},"b.md":{"x":0,"y":0,"w":10,"h":10,"collapsed":false}},"connections":[],"viewState":{"panX":0,"panY":0,"zoom":1}}"#;

    #[test]
    fn diff_has_text_and_canvas_diff_and_survives_bad_json() {
        let (dir, git) = init();
        put(dir.path(), CANVAS_FILE, CANVAS_A);
        put(dir.path(), "chars/a.md", "line1\n");
        put(dir.path(), "blob.bin", "\u{0}\u{1}\u{2}binary");
        let c1 = git.commit("one", &author()).expect("c1");
        put(dir.path(), CANVAS_FILE, CANVAS_B);
        put(dir.path(), "chars/a.md", "line1\nline2\n");
        let c2 = git.commit("two", &author()).expect("c2");
        let d = git.diff(&c1.id, &c2.id).expect("diff");
        let canvas = d
            .files
            .iter()
            .find(|f| f.path == pp(CANVAS_FILE))
            .expect("canvas file");
        let cd = canvas.canvas.as_ref().expect("semantic diff");
        assert_eq!(cd.added_pieces, vec![pp("chars/b.md")]);
        assert_eq!(cd.moved.len(), 1);
        let md = d
            .files
            .iter()
            .find(|f| f.path == pp("chars/a.md"))
            .expect("md");
        assert!(md.textual.contains("+line2"));
        assert!(md.canvas.is_none());

        put(dir.path(), CANVAS_FILE, "{broken");
        let c3 = git.commit("three", &author()).expect("c3");
        let d = git
            .diff(&c2.id, &c3.id)
            .expect("diff never fails on bad json");
        let f = d
            .files
            .iter()
            .find(|f| f.path == pp(CANVAS_FILE))
            .expect("f");
        assert!(f.canvas.is_none());
        assert!(f.textual.contains("broken"));

        assert!(git.diff(&CommitId("nothex".into()), &c3.id).is_err());
    }

    #[test]
    fn binary_diff_is_reported_as_such() {
        let (dir, git) = init();
        std::fs::write(dir.path().join("x.bin"), [0u8, 1, 2, 3]).expect("w");
        let c1 = git.commit("one", &author()).expect("c1");
        std::fs::write(dir.path().join("x.bin"), [0u8, 9, 9, 9, 9]).expect("w");
        let c2 = git.commit("two", &author()).expect("c2");
        let d = git.diff(&c1.id, &c2.id).expect("diff");
        assert_eq!(d.files[0].textual, "Binary files differ");
    }

    #[test]
    fn file_history_and_blame() {
        let (dir, git) = init();
        put(dir.path(), "a.md", "one\ntwo\n");
        put(dir.path(), "other.md", "x");
        let c1 = git.commit("c1", &author()).expect("c1");
        put(dir.path(), "other.md", "y");
        git.commit("c2", &author()).expect("c2");
        put(dir.path(), "a.md", "one\nTWO\nthree\n");
        let c3 = git
            .commit(
                "c3",
                &Author {
                    name: "Bob".into(),
                    email: "bob@example.com".into(),
                },
            )
            .expect("c3");
        let hist = git.file_history(&pp("a.md")).expect("hist");
        assert_eq!(
            hist.iter().map(|c| c.message.as_str()).collect::<Vec<_>>(),
            ["c3", "c1"]
        );
        let blame = git.blame(&pp("a.md"), None).expect("blame");
        assert_eq!(blame.len(), 3);
        assert_eq!(blame[0].commit, c1.id);
        assert_eq!(blame[1].commit, c3.id);
        assert_eq!(blame[1].author.name, "Bob");
        assert_eq!(blame[1].content, "TWO");
        let part = git
            .blame(&pp("a.md"), Some(LineRange { start: 2, end: 3 }))
            .expect("part");
        assert_eq!(
            part.iter().map(|l| l.line_number).collect::<Vec<_>>(),
            [2, 3]
        );
        assert!(matches!(
            git.blame(&pp("nope.md"), None),
            Err(MosaicError::NotFound { .. })
        ));
    }

    #[test]
    fn checkout_parallel_leaves_main_tree_untouched() {
        let (dir, git) = init();
        put(dir.path(), "a.md", "v1");
        put(dir.path(), "sub/b.md", "b1");
        let c1 = git.commit("one", &author()).expect("c1");
        put(dir.path(), "a.md", "v2");
        git.commit("two", &author()).expect("c2");
        put(dir.path(), "a.md", "uncommitted");
        let parent = tempfile::tempdir().expect("p");
        let dest = parent.path().join("version");
        git.checkout_parallel(&c1.id, &dest).expect("checkout");
        assert_eq!(std::fs::read_to_string(dest.join("a.md")).expect("r"), "v1");
        assert_eq!(
            std::fs::read_to_string(dest.join("sub/b.md")).expect("r"),
            "b1"
        );
        assert!(!dest.join(".git").exists());
        assert_eq!(
            std::fs::read_to_string(dir.path().join("a.md")).expect("r"),
            "uncommitted"
        );
        assert!(!dir.path().join(".git/worktrees").exists());
        let s = git.status().expect("s");
        assert_eq!(s.modified, vec![pp("a.md")], "main repo state is unchanged");
        assert!(matches!(
            git.checkout_parallel(&c1.id, &dest),
            Err(MosaicError::AlreadyExists { .. })
        ));
        let empty = parent.path().join("empty");
        std::fs::create_dir(&empty).expect("mk");
        git.checkout_parallel(&c1.id, &empty)
            .expect("empty dest is fine");
    }

    #[test]
    fn restore_snapshots_then_restores_without_moving_head() {
        let (dir, git) = init();
        put(dir.path(), "a.md", "v1");
        put(dir.path(), "gone.md", "will be absent later");
        let c1 = git.commit("one", &author()).expect("c1");
        put(dir.path(), "a.md", "v2");
        put(dir.path(), "new.md", "added later");
        std::fs::remove_file(dir.path().join("gone.md")).expect("rm");
        let c2 = git.commit("two", &author()).expect("c2");
        put(dir.path(), "a.md", "unsaved work in progress");
        put(dir.path(), "draft.md", "untracked draft");

        git.restore(&c1.id).expect("restore");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("a.md")).expect("r"),
            "v1"
        );
        assert_eq!(
            std::fs::read_to_string(dir.path().join("gone.md")).expect("r"),
            "will be absent later"
        );
        assert!(
            !dir.path().join("new.md").exists(),
            "tracked file absent from target is removed"
        );
        assert!(
            dir.path().join("draft.md").exists(),
            "untracked files are not deleted"
        );
        // HEAD did not move and no commit was created.
        let log = git.log(10, 0).expect("log");
        assert_eq!(log[0].id, c2.id);
        assert_eq!(log.len(), 2);
        // The safety snapshot holds the pre-restore working tree.
        let repo = Repository::open(dir.path()).expect("open");
        let refs: Vec<_> = repo
            .references_glob("refs/mosaic/pre-restore/*")
            .expect("glob")
            .flatten()
            .collect();
        assert_eq!(refs.len(), 1);
        let snap = refs[0].peel_to_commit().expect("snap commit");
        let tree = snap.tree().expect("tree");
        let blob = repo
            .find_blob(tree.get_path(Path::new("a.md")).expect("a").id())
            .expect("blob");
        assert_eq!(blob.content(), b"unsaved work in progress");
        assert!(
            tree.get_path(Path::new("draft.md")).is_ok(),
            "untracked draft is in the snapshot"
        );
        // The author can now commit the restored state (or not).
        assert!(git.status().expect("s").total() > 0);
        // A second restore never overwrites the first snapshot.
        git.restore(&c2.id).expect("restore again");
        assert_eq!(
            repo.references_glob("refs/mosaic/pre-restore/*")
                .expect("g")
                .count(),
            2
        );
    }

    fn bare_remote(path: &Path) {
        Repository::init_opts(
            path,
            RepositoryInitOptions::new().bare(true).initial_head("main"),
        )
        .expect("bare");
    }

    fn remote_with_clone() -> (tempfile::TempDir, tempfile::TempDir, Git2Backend, PathBuf) {
        let remote_dir = tempfile::tempdir().expect("remote");
        bare_remote(remote_dir.path());
        let (dir, git) = init();
        let url = remote_dir.path().to_string_lossy().into_owned();
        Repository::open(dir.path())
            .expect("o")
            .remote("origin", &url)
            .expect("remote");
        (remote_dir, dir, git, remote_dir_path(&url))
    }

    fn remote_dir_path(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn remote_management_and_default_resolution_are_repository_local() {
        let (dir, git) = init();
        assert_eq!(git.remote_config().expect("config").effective_default, None);

        let first = tempfile::tempdir().expect("first");
        bare_remote(first.path());
        let first_url = first.path().to_string_lossy().into_owned();
        git.add_remote("origin", &first_url).expect("add origin");
        assert_eq!(
            git.remote_config()
                .expect("fallback")
                .effective_default
                .as_deref(),
            Some("origin")
        );

        let second = tempfile::tempdir().expect("second");
        bare_remote(second.path());
        let second_url = second.path().to_string_lossy().into_owned();
        git.add_remote("backup", &second_url).expect("add backup");
        git.set_default_remote("backup").expect("set default");
        let config = git.remote_config().expect("configured");
        assert_eq!(config.explicit_default.as_deref(), Some("backup"));
        assert_eq!(config.effective_default.as_deref(), Some("backup"));

        let reopened = Git2Backend::new();
        reopened.open_or_init(dir.path()).expect("reopen");
        assert_eq!(
            reopened
                .remote_config()
                .expect("persisted")
                .explicit_default
                .as_deref(),
            Some("backup")
        );

        let local = Repository::open(dir.path())
            .expect("repo")
            .config()
            .expect("config");
        assert_eq!(
            local.get_string(DEFAULT_REMOTE_KEY).expect("local value"),
            "backup"
        );
        git.set_remote_url("backup", &first_url)
            .expect("update URL");
        assert_eq!(git.remote_config().expect("updated").remotes.len(), 2);
        assert!(git.add_remote("backup", &first_url).is_err());
        assert!(git.add_remote("bad name", &first_url).is_err());
        assert!(git.add_remote("empty", "  ").is_err());
        assert!(git
            .add_remote("credentials", "https://user:secret@example.com/repo")
            .is_err());
        assert!(git
            .add_remote("ssh", "ssh://git@example.com/org/repo")
            .is_ok());
        let ssh_remote = git
            .remote_config()
            .expect("ssh config")
            .remotes
            .into_iter()
            .find(|remote| remote.name == "ssh")
            .expect("ssh remote");
        assert_eq!(ssh_remote.url, "ssh://example.com/org/repo");
        assert!(ssh_remote.contains_credentials);
        git.remove_remote("ssh").expect("remove ssh test remote");

        git.remove_remote("backup")
            .expect("remove selected default");
        assert_eq!(
            git.remote_config()
                .expect("origin fallback")
                .effective_default
                .as_deref(),
            Some("origin")
        );
        assert!(git.remove_remote("missing").is_err());
        git.add_remote("upstream", &second_url)
            .expect("add upstream");
        git.set_default_remote("upstream").expect("select upstream");
        git.remove_remote("origin").expect("remove origin");
        assert_eq!(
            git.remote_config()
                .expect("preserved default")
                .effective_default
                .as_deref(),
            Some("upstream")
        );
        git.remove_remote("upstream").expect("remove upstream");
        assert_eq!(
            git.remote_config().expect("no remote").effective_default,
            None
        );
    }

    #[test]
    fn remote_config_reports_invalid_explicit_default_without_fallback() {
        let (_dir, git) = init();
        let remote = tempfile::tempdir().expect("remote");
        bare_remote(remote.path());
        git.add_remote("origin", &remote.path().to_string_lossy())
            .expect("origin");
        Repository::open(git.root.read().as_ref().expect("root"))
            .expect("repo")
            .config()
            .expect("config")
            .open_level(git2::ConfigLevel::Local)
            .expect("local config")
            .set_str(DEFAULT_REMOTE_KEY, "missing")
            .expect("set invalid default");
        let config = git.remote_config().expect("query");
        assert_eq!(config.explicit_default.as_deref(), Some("missing"));
        assert_eq!(config.effective_default, None);
        assert!(!config.default_is_valid);
        assert!(git.push(GitAuth::None).is_err());
    }

    #[test]
    fn remote_urls_are_sanitized_without_modifying_repository_config() {
        let (_dir, git) = init();
        let raw_url = "https://user:secret@example.com/repo?access_token=hidden";
        Repository::open(git.root.read().as_ref().expect("root"))
            .expect("repo")
            .remote("origin", raw_url)
            .expect("remote");
        let config = git.remote_config().expect("config");
        assert_eq!(
            config.remotes[0].url,
            "https://example.com/repo?access_token=<redacted>"
        );
        assert!(config.remotes[0].contains_credentials);
        assert_eq!(
            Repository::open(git.root.read().as_ref().expect("root"))
                .expect("repo")
                .find_remote("origin")
                .expect("remote")
                .url(),
            Some(raw_url),
            "reading settings must not rewrite existing configuration"
        );
        assert_eq!(
            sanitize_remote_url("git@github.com:org/repo").0,
            "github.com:org/repo"
        );
    }

    #[test]
    fn pull_uses_default_transport_and_configured_merge_target() {
        let origin_dir = tempfile::tempdir().expect("origin");
        let chosen_dir = tempfile::tempdir().expect("chosen");
        bare_remote(origin_dir.path());
        bare_remote(chosen_dir.path());
        let (dir, git) = init();
        let origin_url = origin_dir.path().to_string_lossy().into_owned();
        let chosen_url = chosen_dir.path().to_string_lossy().into_owned();
        git.add_remote("origin", &origin_url)
            .expect("origin remote");
        git.add_remote("chosen", &chosen_url)
            .expect("chosen remote");

        put(dir.path(), "note.md", "base");
        git.commit("base", &author()).expect("base");
        git.set_default_remote("chosen").expect("select chosen");
        git.push(GitAuth::None).expect("push base to chosen");
        let repo = Repository::open(dir.path()).expect("repo");
        repo.find_remote("origin")
            .expect("origin")
            .push(&["refs/heads/main:refs/heads/main"], None)
            .expect("seed origin");

        let parent = tempfile::tempdir().expect("parent");
        let source_path = parent.path().join("source");
        git.clone_repo(&chosen_url, &source_path, GitAuth::None)
            .expect("clone chosen");
        let source = Git2Backend::new();
        source.open_or_init(&source_path).expect("open source");
        put(&source_path, "note.md", "from chosen");
        source
            .commit("chosen update", &author())
            .expect("commit chosen");
        source.push(GitAuth::None).expect("push chosen");

        let mut config = repo.config().expect("config");
        config
            .set_str("branch.main.remote", "origin")
            .expect("tracking remote");
        config
            .set_str("branch.main.merge", "refs/heads/main")
            .expect("merge target");
        let report = git.pull(GitAuth::None).expect("pull selected transport");
        assert!(report.updated);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("note.md")).expect("content"),
            "from chosen"
        );
        assert_eq!(
            repo.config()
                .expect("config")
                .get_string("branch.main.remote")
                .expect("unchanged tracking"),
            "origin"
        );
    }

    #[test]
    fn pull_rejects_an_unusable_configured_merge_target() {
        let (_remote, dir, git, _) = remote_with_clone();
        put(dir.path(), "note.md", "base");
        git.commit("base", &author()).expect("commit");
        Repository::open(dir.path())
            .expect("repo")
            .config()
            .expect("config")
            .set_str("branch.main.merge", "refs/tags/not-a-branch")
            .expect("invalid merge target");
        let error = git.pull(GitAuth::None).expect_err("pull rejects target");
        assert!(error.to_string().contains("not a usable refs/heads target"));
    }

    #[test]
    fn push_clone_and_fast_forward_pull() {
        let (remote_dir, dir, git, url) = remote_with_clone();
        put(dir.path(), "a.md", "one");
        git.commit("c1", &author()).expect("c1");
        put(dir.path(), "a.md", "two");
        git.commit("c2", &author()).expect("c2");
        let r = git.push(GitAuth::None).expect("push");
        assert_eq!(
            r,
            PushReport {
                updated: true,
                commits_pushed: 2
            }
        );
        let again = git.push(GitAuth::None).expect("push again");
        assert_eq!(
            again,
            PushReport {
                updated: false,
                commits_pushed: 0
            }
        );
        Repository::open(dir.path())
            .expect("repo")
            .config()
            .expect("config")
            .set_str(DEFAULT_REMOTE_KEY, "nope")
            .expect("invalid explicit default");
        assert!(matches!(
            git.push(GitAuth::None),
            Err(MosaicError::Git { .. })
        ));
        Repository::open(dir.path())
            .expect("repo")
            .config()
            .expect("config")
            .remove(DEFAULT_REMOTE_KEY)
            .expect("clear invalid default");

        // second clone, then fast-forward pull after a new push
        let parent = tempfile::tempdir().expect("p");
        let dest = parent.path().join("clone");
        git.clone_repo(&url.to_string_lossy(), &dest, GitAuth::None)
            .expect("clone");
        let other = Git2Backend::new();
        other.open_or_init(&dest).expect("open clone");
        assert_eq!(
            std::fs::read_to_string(dest.join("a.md")).expect("r"),
            "two"
        );
        assert!(dest.join(".git/info/exclude").exists());

        put(dir.path(), "a.md", "three");
        git.commit("c3", &author()).expect("c3");
        git.push(GitAuth::None).expect("push3");
        let pr = other.pull(GitAuth::None).expect("pull");
        assert_eq!(
            pr,
            PullReport {
                updated: true,
                commits_pulled: 1,
                conflicts: vec![]
            }
        );
        assert_eq!(
            std::fs::read_to_string(dest.join("a.md")).expect("r"),
            "three"
        );
        let up = other.pull(GitAuth::None).expect("pull again");
        assert!(!up.updated);
        drop(remote_dir);
    }

    #[test]
    fn pull_refuses_with_uncommitted_changes() {
        let (_remote, dir, git, _url) = remote_with_clone();
        put(dir.path(), "a.md", "one");
        git.commit("c1", &author()).expect("c1");
        git.push(GitAuth::None).expect("push");
        put(dir.path(), "a.md", "dirty");
        assert!(matches!(
            git.pull(GitAuth::None),
            Err(MosaicError::Git { .. })
        ));
    }

    #[test]
    fn diverged_pull_merges_cleanly_or_aborts_on_conflict() {
        let (_remote, dir, git, url) = remote_with_clone();
        put(dir.path(), "a.md", "base\n");
        put(dir.path(), "b.md", "base\n");
        git.commit("base", &author()).expect("base");
        git.push(GitAuth::None).expect("push");

        let parent = tempfile::tempdir().expect("p");
        let dest = parent.path().join("other");
        git.clone_repo(&url.to_string_lossy(), &dest, GitAuth::None)
            .expect("clone");
        let other = Git2Backend::new();
        other.open_or_init(&dest).expect("open");

        // Clean diverge: different files.
        put(dir.path(), "b.md", "from first\n");
        git.commit("first edits b", &author()).expect("c");
        git.push(GitAuth::None).expect("push");
        put(&dest, "c.md", "from other\n");
        other.commit("other adds c", &author()).expect("c");
        let merged = other.pull(GitAuth::None).expect("merge");
        assert!(merged.updated && merged.conflicts.is_empty());
        assert_eq!(
            std::fs::read_to_string(dest.join("b.md")).expect("r"),
            "from first\n"
        );
        assert!(dest.join("c.md").exists());
        assert_eq!(other.status().expect("s").total(), 0);

        // Conflicting diverge: both edit a.md.
        put(dir.path(), "a.md", "first version\n");
        git.commit("first edits a", &author()).expect("c");
        git.push(GitAuth::None).expect("push");
        put(&dest, "a.md", "other version\n");
        let head_before = other.log(1, 0).expect("log")[0].id.clone();
        other.commit("other edits a", &author()).expect("c");
        let head_before_pull = other.log(1, 0).expect("log")[0].id.clone();
        assert_ne!(head_before, head_before_pull);
        let report = other.pull(GitAuth::None).expect("pull reports conflict");
        assert!(!report.updated);
        assert_eq!(report.conflicts, vec![pp("a.md")]);
        // clean state: not mid-merge, file untouched, HEAD unchanged
        let repo = Repository::open(&dest).expect("open");
        assert_eq!(repo.state(), git2::RepositoryState::Clean);
        assert_eq!(
            std::fs::read_to_string(dest.join("a.md")).expect("r"),
            "other version\n"
        );
        assert_eq!(other.log(1, 0).expect("log")[0].id, head_before_pull);
        assert_eq!(other.status().expect("s").total(), 0);
        assert!(!std::fs::read_to_string(dest.join("a.md"))
            .expect("r")
            .contains("<<<<"));
    }

    struct CountingProvider(AtomicUsize);
    impl CredentialsProvider for CountingProvider {
        fn load(&self, _remote: &str) -> MosaicResult<GitAuth> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(GitAuth::None)
        }
    }

    #[test]
    fn provider_is_called_once_per_remote_operation_and_explicit_auth_wins() {
        let remote_dir = tempfile::tempdir().expect("remote");
        bare_remote(remote_dir.path());
        let provider = Arc::new(CountingProvider(AtomicUsize::new(0)));
        let git = Git2Backend::with_credentials(provider.clone());
        let dir = tempfile::tempdir().expect("d");
        git.open_or_init(dir.path()).expect("init");
        Repository::open(dir.path())
            .expect("o")
            .remote("origin", &remote_dir.path().to_string_lossy())
            .expect("remote");
        put(dir.path(), "a.md", "x");
        git.commit("c", &author()).expect("c");
        git.push(GitAuth::None).expect("push");
        assert_eq!(provider.0.load(Ordering::SeqCst), 1);
        git.pull(GitAuth::None).expect("pull");
        assert_eq!(provider.0.load(Ordering::SeqCst), 2);
        git.push(GitAuth::Token { token: "t".into() })
            .expect("explicit");
        assert_eq!(
            provider.0.load(Ordering::SeqCst),
            2,
            "explicit auth skips the provider"
        );
    }

    #[test]
    fn commits_expose_their_parents() {
        let (dir, git) = init();
        put(dir.path(), "a.md", "1");
        let c1 = git.commit("one", &author()).expect("c1");
        put(dir.path(), "a.md", "2");
        let c2 = git.commit("two", &author()).expect("c2");
        assert!(c1.parents.is_empty());
        assert_eq!(c2.parents, vec![c1.id.clone()]);
        let log = git.log(10, 0).expect("log");
        assert_eq!(log[0].parents, vec![c1.id]);
    }

    #[test]
    fn file_at_reads_old_content_without_touching_the_tree() {
        let (dir, git) = init();
        put(dir.path(), "a.md", "version one");
        std::fs::write(dir.path().join("blob.bin"), [0u8, 1, 2]).expect("w");
        let c1 = git.commit("one", &author()).expect("c1");
        put(dir.path(), "a.md", "version two");
        git.commit("two", &author()).expect("c2");
        put(dir.path(), "a.md", "uncommitted");
        assert_eq!(
            git.file_at(&c1.id, &pp("a.md")).expect("old"),
            "version one"
        );
        assert_eq!(
            std::fs::read_to_string(dir.path().join("a.md")).expect("r"),
            "uncommitted"
        );
        assert!(matches!(
            git.file_at(&c1.id, &pp("nope.md")),
            Err(MosaicError::NotFound { .. })
        ));
        assert!(matches!(
            git.file_at(&c1.id, &pp("blob.bin")),
            Err(MosaicError::Unsupported { .. })
        ));
        assert!(git.file_at(&CommitId("zzz".into()), &pp("a.md")).is_err());
    }

    #[test]
    fn status_reports_upstream_ahead_and_behind() {
        // no remote: nothing to compare
        let (dir0, git0) = init();
        put(dir0.path(), "a.md", "x");
        git0.commit("c", &author()).expect("c");
        let s0 = git0.status().expect("s");
        assert_eq!((s0.upstream.clone(), s0.ahead, s0.behind), (None, 0, 0));

        // remote configured but never pushed: every local commit is ahead
        let (_remote, dir, git, url) = remote_with_clone();
        put(dir.path(), "a.md", "one");
        git.commit("c1", &author()).expect("c1");
        put(dir.path(), "a.md", "two");
        git.commit("c2", &author()).expect("c2");
        let s = git.status().expect("s");
        assert_eq!((s.upstream.clone(), s.ahead, s.behind), (None, 2, 0));

        git.push(GitAuth::None).expect("push");
        let s = git.status().expect("s");
        assert_eq!(
            (s.upstream.as_deref(), s.ahead, s.behind),
            (Some("origin/main"), 0, 0)
        );

        put(dir.path(), "a.md", "three");
        git.commit("c3", &author()).expect("c3");
        assert_eq!(git.status().expect("s").ahead, 1);

        // behind: a second clone pushes, the first fetches without merging
        git.push(GitAuth::None).expect("push c3");
        let parent = tempfile::tempdir().expect("p");
        let other_dir = parent.path().join("other");
        git.clone_repo(&url.to_string_lossy(), &other_dir, GitAuth::None)
            .expect("clone");
        let other = Git2Backend::new();
        other.open_or_init(&other_dir).expect("open");
        put(&other_dir, "b.md", "from other");
        other.commit("other", &author()).expect("c");
        other.push(GitAuth::None).expect("push");
        let repo = Repository::open(dir.path()).expect("o");
        repo.find_remote("origin")
            .expect("remote")
            .fetch(&["+refs/heads/main:refs/remotes/origin/main"], None, None)
            .expect("fetch");
        let s = git.status().expect("s");
        assert_eq!((s.ahead, s.behind), (0, 1));
    }

    #[test]
    fn auth_debug_redacts_token() {
        let s = format!(
            "{:?}",
            GitAuth::Token {
                token: "super-secret".into()
            }
        );
        assert!(!s.contains("super-secret"));
        assert!(s.contains("redacted"));
    }

    #[test]
    fn unopened_backend_reports_a_git_error() {
        let git = Git2Backend::new();
        assert!(matches!(git.status(), Err(MosaicError::Git { .. })));
    }
}
