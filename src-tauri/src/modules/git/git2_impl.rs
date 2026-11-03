use super::backend::*;
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::ProjectPath;
use git2::build::RepoBuilder;
use git2::{
    BlameOptions, Cred, CredentialType, FetchOptions, IndexAddOption,
    MergeOptions, Oid, PushOptions, RemoteCallbacks, Repository, ResetType, StatusOptions,
    WorktreeAddOptions,
};
use git2::build::CheckoutBuilder;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub struct Git2Backend {
    repository: Mutex<Option<Repository>>,
    credentials: Option<Arc<dyn CredentialsProvider>>,
}

impl Git2Backend {
    pub fn new() -> Self {
        Self { repository: Mutex::new(None), credentials: None }
    }

    pub fn with_credentials(provider: Arc<dyn CredentialsProvider>) -> Self {
        Self { repository: Mutex::new(None), credentials: Some(provider) }
    }

    fn resolve_auth(&self, remote: &str, supplied: GitAuth) -> MosaicResult<GitAuth> {
        match &self.credentials {
            Some(provider) => provider.load(remote),
            None => Ok(supplied),
        }
    }

    fn repo_guard(&self) -> MosaicResult<std::sync::MutexGuard<'_, Option<Repository>>> {
        self.repository.lock().map_err(|_| MosaicError::internal("git repository lock poisoned"))
    }
}

impl Default for Git2Backend {
    fn default() -> Self { Self::new() }
}

impl GitBackend for Git2Backend {
    fn open_or_init(&self, root: &Path) -> MosaicResult<()> {
        let repository = Repository::open(root).or_else(|_| Repository::init(root))
            .map_err(|error| MosaicError::git("open or initialize repository", error))?;
        *self.repo_guard()? = Some(repository);
        Ok(())
    }

    fn status(&self) -> MosaicResult<GitStatus> {
        let guard = self.repo_guard()?;
        let repo = guard.as_ref().ok_or_else(|| MosaicError::internal("git repository is not open"))?;
        let branch = repo.head().ok().and_then(|head| head.shorthand().map(str::to_owned));
        let mut options = StatusOptions::new();
        options.include_untracked(true).recurse_untracked_dirs(true)
            .renames_head_to_index(true).renames_index_to_workdir(true);
        let statuses = repo.statuses(Some(&mut options))
            .map_err(|error| MosaicError::git("read repository status", error))?;
        let mut status = GitStatus { branch, ..GitStatus::default() };
        for item in statuses.iter() {
            let Some(raw_path) = item.path() else { continue };
            let Ok(path) = ProjectPath::new(raw_path) else { continue };
            let flags = item.status();
            if flags.is_index_new() {
                status.added.push(path.clone());
            }
            if flags.is_wt_modified() || flags.is_index_modified() || flags.is_conflicted() {
                status.modified.push(path.clone());
            }
            if flags.is_wt_deleted() || flags.is_index_deleted() {
                status.deleted.push(path.clone());
            }
            if flags.is_wt_new() && !flags.is_index_new() {
                status.untracked.push(path);
            }
        }
        Ok(status)
    }

    fn commit(&self, message: &str, author: &Author) -> MosaicResult<CommitInfo> {
        let guard = self.repo_guard()?;
        let repo = guard.as_ref().ok_or_else(|| MosaicError::internal("git repository is not open"))?;
        let mut index = repo.index().map_err(|error| MosaicError::git("open index", error))?;
        index.add_all(["*"].iter(), IndexAddOption::DEFAULT, None)
            .map_err(|error| MosaicError::git("stage working tree", error))?;
        index.update_all(["*"].iter(), None)
            .map_err(|error| MosaicError::git("update index", error))?;
        let tree_id = index.write_tree().map_err(|error| MosaicError::git("write index tree", error))?;
        let tree = repo.find_tree(tree_id).map_err(|error| MosaicError::git("find commit tree", error))?;
        let signature = git2::Signature::now(&author.name, &author.email)
            .map_err(|error| MosaicError::git("create commit signature", error))?;

        let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
        if let Some(parent) = parent.as_ref() {
            let parent_tree = parent.tree().map_err(|error| MosaicError::git("read parent tree", error))?;
            if parent_tree.id() == tree.id() {
                return Ok(commit_info(parent));
            }
            let id = repo.commit(Some("HEAD"), &signature, &signature, message, &tree, &[parent])
                .map_err(|error| MosaicError::git("create commit", error))?;
            let commit = repo.find_commit(id).map_err(|error| MosaicError::git("read created commit", error))?;
            Ok(commit_info(&commit))
        } else {
            let id = repo.commit(Some("HEAD"), &signature, &signature, message, &tree, &[])
                .map_err(|error| MosaicError::git("create initial commit", error))?;
            let commit = repo.find_commit(id).map_err(|error| MosaicError::git("read created commit", error))?;
            Ok(commit_info(&commit))
        }
    }

    fn log(&self, limit: usize, offset: usize) -> MosaicResult<Vec<CommitInfo>> {
        let guard = self.repo_guard()?;
        let repo = guard.as_ref().ok_or_else(|| MosaicError::internal("git repository is not open"))?;
        let mut walk = repo.revwalk().map_err(|error| MosaicError::git("create revision walk", error))?;
        if walk.push_head().is_err() { return Ok(Vec::new()); }
        walk.set_sorting(git2::Sort::TIME | git2::Sort::TOPOLOGICAL)
            .map_err(|error| MosaicError::git("sort revision walk", error))?;
        let mut result = Vec::new();
        for oid in walk.skip(offset).take(limit) {
            let oid = oid.map_err(|error| MosaicError::git("walk commit history", error))?;
            let commit = repo.find_commit(oid).map_err(|error| MosaicError::git("read commit", error))?;
            result.push(commit_info(&commit));
        }
        Ok(result)
    }

    fn diff(&self, from: &CommitId, to: &CommitId) -> MosaicResult<DiffResult> {
        let guard = self.repo_guard()?;
        let repo = guard.as_ref().ok_or_else(|| MosaicError::internal("git repository is not open"))?;
        super::diff::diff_commits(repo, from, to)
    }

    fn file_history(&self, path: &ProjectPath) -> MosaicResult<Vec<CommitInfo>> {
        let guard = self.repo_guard()?;
        let repo = guard.as_ref().ok_or_else(|| MosaicError::internal("git repository is not open"))?;
        let mut walk = repo.revwalk().map_err(|error| MosaicError::git("create file history walk", error))?;
        if walk.push_head().is_err() { return Ok(Vec::new()); }
        walk.set_sorting(git2::Sort::TIME | git2::Sort::TOPOLOGICAL)
            .map_err(|error| MosaicError::git("sort file history", error))?;
        let mut result = Vec::new();
        for oid in walk {
            let oid = oid.map_err(|error| MosaicError::git("walk file history", error))?;
            let commit = repo.find_commit(oid).map_err(|error| MosaicError::git("read history commit", error))?;
            let tree = commit.tree().map_err(|error| MosaicError::git("read history tree", error))?;
            if tree.get_path(path.as_path()).is_ok() {
                result.push(commit_info(&commit));
            }
        }
        Ok(result)
    }

    fn blame(&self, path: &ProjectPath, range: Option<LineRange>) -> MosaicResult<Vec<BlameLine>> {
        let guard = self.repo_guard()?;
        let repo = guard.as_ref().ok_or_else(|| MosaicError::internal("git repository is not open"))?;
        let mut options = BlameOptions::new();
        let blame = repo.blame_file(path.as_path(), Some(&mut options))
            .map_err(|error| MosaicError::git("blame file", error))?;
        let head = repo.head().map_err(|error| MosaicError::git("read HEAD", error))?;
        let commit = head.peel_to_commit().map_err(|error| MosaicError::git("read HEAD commit", error))?;
        let tree = commit.tree().map_err(|error| MosaicError::git("read HEAD tree", error))?;
        let blob = tree.get_path(path.as_path()).ok()
            .and_then(|entry| repo.find_blob(entry.id()).ok());
        let contents = blob.map(|value| String::from_utf8_lossy(value.content()).into_owned()).unwrap_or_default();
        let lines: Vec<_> = contents.lines().collect();
        let start = range.map(|value| value.start.max(1)).unwrap_or(1);
        let end = range.map(|value| value.end).unwrap_or(lines.len());
        let mut result = Vec::new();
        for line_number in start..=end.min(lines.len()) {
            if let Some(hunk) = blame.get_line(line_number) {
                let signature = hunk.orig_signature();
                let commit_id = hunk.orig_commit_id();
                result.push(BlameLine {
                    line_number,
                    commit: CommitId(commit_id.to_string()),
                    author: Author {
                        name: signature.name().unwrap_or("unknown").to_owned(),
                        email: signature.email().unwrap_or("").to_owned(),
                    },
                    timestamp: signature.when().seconds(),
                    content: lines.get(line_number - 1).copied().unwrap_or_default().to_owned(),
                });
            }
        }
        Ok(result)
    }

    fn checkout_parallel(&self, commit: &CommitId, dest: &Path) -> MosaicResult<()> {
        let guard = self.repo_guard()?;
        let repo = guard.as_ref().ok_or_else(|| MosaicError::internal("git repository is not open"))?;
        let oid = Oid::from_str(&commit.0).map_err(|error| MosaicError::git("parse worktree commit", error))?;
        let target = repo.find_commit(oid).map_err(|error| MosaicError::git("find worktree commit", error))?;
        let short = &commit.0[..commit.0.len().min(10)];
        let branch_name = format!("mosaicplus-worktree-{short}");
        let branch = repo.branch(&branch_name, &target, true)
        .map_err(|error| MosaicError::git("create worktree reference", error))?;
        let reference = branch.into_reference();   // consome Branch, devolve Reference
        let name = dest.file_name().and_then(|value| value.to_str()).unwrap_or("mosaicplus-worktree");
        let mut options = WorktreeAddOptions::new();
        options.reference(Some(&reference));
        repo.worktree(name, dest, Some(&options))
        .map_err(|error| MosaicError::git("create parallel worktree", error))?;
        repo.worktree(name, dest, Some(&options))
            .map_err(|error| MosaicError::git("create parallel worktree", error))?;
        Ok(())
    }

    fn restore(&self, commit: &CommitId) -> MosaicResult<()> {
        let guard = self.repo_guard()?;
        let repo = guard.as_ref().ok_or_else(|| MosaicError::internal("git repository is not open"))?;
        let object = repo.revparse_single(&commit.0)
            .map_err(|error| MosaicError::git("resolve restore commit", error))?;
        repo.reset(&object, ResetType::Hard, None)
            .map_err(|error| MosaicError::git("reset working tree", error))?;
        repo.checkout_head(Some(CheckoutBuilder::new().force()))
            .map_err(|error| MosaicError::git("checkout restored tree", error))?;
        Ok(())
    }

    fn clone_repo(&self, url: &str, dest: &Path, auth: GitAuth) -> MosaicResult<()> {
        let auth = self.resolve_auth(url, auth)?;
        let mut builder = RepoBuilder::new();
        let options = fetch_options(auth);   // sem `mut`
        builder.fetch_options(options);      // por valor
        builder.clone(url, dest).map_err(|error| {
            if error.code() == git2::ErrorCode::Auth {
                MosaicError::AuthRequired { remote: url.to_owned() }
            } else {
                MosaicError::git("clone repository", error)
            }
        })?;
        Ok(())
    }

    fn push(&self, remote_name: &str, auth: GitAuth) -> MosaicResult<PushReport> {
        let auth = self.resolve_auth(remote_name, auth)?;
        let guard = self.repo_guard()?;
        let repo = guard.as_ref().ok_or_else(|| MosaicError::internal("git repository is not open"))?;
        let head = repo.head().map_err(|error| MosaicError::git("read push HEAD", error))?;
        let branch = head.shorthand().ok_or_else(|| MosaicError::internal("HEAD has no branch name"))?;
        let local_oid = head.target().ok_or_else(|| MosaicError::internal("HEAD has no target"))?;
        let tracking = format!("refs/remotes/{remote_name}/{branch}");
        let commits_pushed = repo.find_reference(&tracking).ok()
            .and_then(|reference| reference.target())
            .and_then(|remote_oid| repo.graph_ahead_behind(local_oid, remote_oid).ok())
            .map(|(ahead, _)| ahead)
            .unwrap_or(1);
        let mut remote = repo.find_remote(remote_name)
            .map_err(|error| MosaicError::git("find push remote", error))?;
        let mut options = push_options(auth);
        remote.push(&[format!("refs/heads/{branch}:refs/heads/{branch}")], Some(&mut options))
            .map_err(|error| {
                if error.code() == git2::ErrorCode::Auth { MosaicError::AuthRequired { remote: remote_name.to_owned() } }
                else { MosaicError::git("push commits", error) }
            })?;
        Ok(PushReport { updated: commits_pushed > 0, commits_pushed })
    }

    fn pull(&self, remote_name: &str, auth: GitAuth) -> MosaicResult<PullReport> {
        let auth = self.resolve_auth(remote_name, auth)?;
        let guard = self.repo_guard()?;
        let repo = guard.as_ref().ok_or_else(|| MosaicError::internal("git repository is not open"))?;
        let head = repo.head().map_err(|error| MosaicError::git("read pull HEAD", error))?;
        let branch = head.shorthand().ok_or_else(|| MosaicError::internal("HEAD has no branch name"))?.to_owned();
        let before = head.target().ok_or_else(|| MosaicError::internal("HEAD has no target"))?;
        let mut remote = repo.find_remote(remote_name)
            .map_err(|error| MosaicError::git("find pull remote", error))?;
        let mut options = fetch_options(auth);
        remote.fetch(&[branch.as_str()], Some(&mut options), None)
            .map_err(|error| {
                if error.code() == git2::ErrorCode::Auth { MosaicError::AuthRequired { remote: remote_name.to_owned() } }
                else { MosaicError::git("fetch remote", error) }
            })?;
        let fetch_head = repo.find_reference("FETCH_HEAD")
            .map_err(|error| MosaicError::git("read FETCH_HEAD", error))?;
        let fetch_commit = fetch_head.peel_to_commit()
            .map_err(|error| MosaicError::git("resolve fetched commit", error))?;
        let annotated = repo.find_annotated_commit(fetch_commit.id())
            .map_err(|error| MosaicError::git("annotate fetched commit", error))?;
        let (analysis, _) = repo.merge_analysis(&[&annotated])
            .map_err(|error| MosaicError::git("analyze pull merge", error))?;

        if analysis.is_up_to_date() {
            return Ok(PullReport::default());
        }
        if analysis.is_fast_forward() {
            let ref_name = format!("refs/heads/{branch}");
            let commits_pulled = repo.graph_ahead_behind(before, fetch_commit.id())
                .map(|(_, behind)| behind).unwrap_or(1);
            let mut reference = repo.find_reference(&ref_name)
                .map_err(|error| MosaicError::git("find local branch", error))?;
            reference.set_target(fetch_commit.id(), "fast-forward")
                .map_err(|error| MosaicError::git("fast-forward branch", error))?;
            repo.set_head(&ref_name).map_err(|error| MosaicError::git("set pull HEAD", error))?;
            repo.checkout_head(Some(CheckoutBuilder::new().force()))
                .map_err(|error| MosaicError::git("checkout pulled tree", error))?;
            return Ok(PullReport { updated: true, commits_pulled, conflicts: Vec::new() });
        }

        let mut merge_options = MergeOptions::new();
        repo.merge(&[&annotated], Some(&mut merge_options), None)
            .map_err(|error| MosaicError::git("merge fetched commits", error))?;
        let mut index = repo.index().map_err(|error| MosaicError::git("read merge index", error))?;
        if index.has_conflicts() {
            let mut conflicts = Vec::new();
            if let Ok(items) = index.conflicts() {
                for conflict in items.flatten() {
                    if let Some(entry) = conflict.their.or(conflict.our).or(conflict.ancestor) {
                        if let Ok(path) = std::str::from_utf8(&entry.path) {
                            if let Ok(path) = ProjectPath::new(path) { conflicts.push(path); }
                        }
                    }
                }
            }
            repo.cleanup_state().map_err(|error| MosaicError::git("clean merge state", error))?;
            return Ok(PullReport { updated: false, commits_pulled: 0, conflicts });
        }

        let tree_id = index.write_tree().map_err(|error| MosaicError::git("write merge tree", error))?;
        let tree = repo.find_tree(tree_id).map_err(|error| MosaicError::git("read merge tree", error))?;
        let local = repo.find_commit(before).map_err(|error| MosaicError::git("read local merge parent", error))?;
        let signature = repo.signature().map_err(|error| MosaicError::git("read git signature", error))?;
        repo.commit(Some("HEAD"), &signature, &signature, "Merge remote changes", &tree, &[&local, &fetch_commit])
            .map_err(|error| MosaicError::git("commit merge", error))?;
        repo.cleanup_state().map_err(|error| MosaicError::git("clean merge state", error))?;
        Ok(PullReport { updated: true, commits_pulled: 1, conflicts: Vec::new() })
    }
}

fn commit_info(commit: &git2::Commit<'_>) -> CommitInfo {
    let signature = commit.author();
    let id = commit.id().to_string();
    CommitInfo {
        short_id: id.chars().take(10).collect(),
        id: CommitId(id),
        message: commit.message().unwrap_or("").to_owned(),
        author: Author {
            name: signature.name().unwrap_or("unknown").to_owned(),
            email: signature.email().unwrap_or("").to_owned(),
        },
        timestamp: commit.time().seconds(),
    }
}

fn remote_callbacks(auth: GitAuth) -> RemoteCallbacks<'static> {
    let mut callbacks = RemoteCallbacks::new();
    callbacks.credentials(move |_url, username_from_url, allowed: CredentialType| {
        match &auth {
            GitAuth::SshAgent if allowed.contains(CredentialType::SSH_KEY) => {
                Cred::ssh_key_from_agent(username_from_url.unwrap_or("git"))
            }
            GitAuth::SshKey { key_path } if allowed.contains(CredentialType::SSH_KEY) => {
                Cred::ssh_key(username_from_url.unwrap_or("git"), None, key_path, None)
            }
            GitAuth::Token { token } if allowed.contains(CredentialType::USER_PASS_PLAINTEXT) => {
                Cred::userpass_plaintext(username_from_url.unwrap_or("x-access-token"), token)
            }
            GitAuth::None => Cred::default(),
            _ => Err(git2::Error::from_str("credential type is not supported by the configured auth method")),
        }
    });
    callbacks
}

fn fetch_options(auth: GitAuth) -> FetchOptions<'static> {
    let mut options = FetchOptions::new();
    options.remote_callbacks(remote_callbacks(auth));
    options
}

fn push_options(auth: GitAuth) -> PushOptions<'static> {
    let mut options = PushOptions::new();
    options.remote_callbacks(remote_callbacks(auth));
    options
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::git::StatusCache;

    #[test]
    fn init_status_commit_and_log() {
        let dir = tempfile::tempdir().unwrap();
        let backend = Git2Backend::new();
        backend.open_or_init(dir.path()).unwrap();
        std::fs::write(dir.path().join("chapter.md"), "# Chapter\n").unwrap();
        let status = backend.status().unwrap();
        assert!(status.untracked.iter().any(|path| path.to_string_lossy() == "chapter.md"));
        backend.commit("initial", &Author { name: "Mosaic Test".into(), email: "test@example.invalid".into() }).unwrap();
        let status = backend.status().unwrap();
        assert!(status.modified.is_empty());
        assert!(status.added.is_empty());
        assert!(status.deleted.is_empty());
        assert!(status.untracked.is_empty());
        assert_eq!(backend.log(10, 0).unwrap().len(), 1);
    }

    #[test]
    fn status_cache_stores_and_invalidates() {
        let dir = tempfile::tempdir().unwrap();
        let backend = Git2Backend::new();
        backend.open_or_init(dir.path()).unwrap();
        let cache = StatusCache::new();
        assert!(cache.get().is_none());
        cache.refresh(&backend).unwrap();
        assert!(cache.get().is_some());
        cache.invalidate();
        assert!(cache.get().is_none());
    }
}
