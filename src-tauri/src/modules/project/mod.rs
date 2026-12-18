//! Orchestrates one open project: store + persistence + watcher + git + export,
//! plus the background tasks that keep them consistent.

mod app;
mod import;
mod recent;
mod tasks;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{broadcast, mpsc, Notify};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::export::{self, ExportFormat, ExportOptions, ExportReport};
use crate::modules::fs::{self, FsEvent, ScanOptions, WatcherHandle};
use crate::modules::git::{
    Author, BlameLine, CommitId, CommitInfo, CompareRequest, Comparison, DiffResult,
    FileComparison, GitAuth, GitBackend, GitRefs, GitStatus, LineRange, PullReport, PushReport,
    ResolvedRef, StatusCache,
};
use crate::modules::paths::{DirEntry, EntryKind, ProjectPath};
use crate::modules::persist::{PersistCallback, PersistError, PersistOptions, PersistWorker};
use crate::modules::store::{
    is_loadable_path, load_populated, DirtySummary, DomainEvent, ProjectState, ReconcileReport,
};

pub use app::App;
pub use import::{
    AssetData, ImportKind, ImportReport, ImportSkip, ImportedFile, UnresolvedReference,
};
pub use recent::{RecentEntry, RecentProjects};

const QUEUE_CAPACITY: usize = 1024;

/// Tunables (tests use short intervals).
#[derive(Debug, Clone)]
pub struct ProjectConfig {
    /// Persistence worker options.
    pub persist: PersistOptions,
    /// Full reconcile interval.
    pub reconcile_interval: Duration,
    /// How often deferred persistence commands are retried.
    pub resync_interval: Duration,
    /// Quiet time before the git status is recomputed.
    pub status_debounce: Duration,
}

impl Default for ProjectConfig {
    fn default() -> Self {
        Self {
            persist: PersistOptions::default(),
            reconcile_interval: Duration::from_secs(30),
            resync_interval: Duration::from_secs(1),
            status_debounce: Duration::from_secs(2),
        }
    }
}

/// Snapshot returned when a project is opened.
#[derive(Debug, Clone)]
pub struct ProjectInfo {
    /// Absolute root.
    pub path: PathBuf,
    /// Folder name.
    pub name: String,
    /// Current git branch.
    pub branch: Option<String>,
    /// Full tree.
    pub tree: Vec<DirEntry>,
    /// Save-queue counters.
    pub dirty: DirtySummary,
}

struct Callback {
    state: Arc<ProjectState>,
    status_notify: Arc<Notify>,
}

impl PersistCallback for Callback {
    fn on_saved(&self, path: ProjectPath, hash: fs::Blake3Hash) {
        self.state.on_persist_completed(&path, hash);
        self.status_notify.notify_one();
    }
    fn on_error(&self, error: PersistError) {
        self.state.on_persist_error(error);
    }
}

/// An open project.
pub struct Project {
    root: PathBuf,
    name: String,
    state: Arc<ProjectState>,
    git: Arc<dyn GitBackend>,
    status_cache: Arc<StatusCache>,
    status_notify: Arc<Notify>,
    events_tx: broadcast::Sender<DomainEvent>,
    worker: tokio::sync::Mutex<Option<PersistWorker>>,
    watcher: parking_lot::Mutex<Option<WatcherHandle>>,
    tasks: parking_lot::Mutex<Vec<JoinHandle<()>>>,
    cancel: CancellationToken,
}

async fn blocking<T, F>(f: F) -> MosaicResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> MosaicResult<T> + Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| MosaicError::internal(format!("blocking task failed: {e}")))?
}

impl Project {
    /// Opens `root`: git init if needed, scan, load `.md` + canvas files, start
    /// the persistence worker, the watcher and the background tasks.
    pub async fn open(
        root: &Path,
        git: Arc<dyn GitBackend>,
        config: ProjectConfig,
    ) -> MosaicResult<Arc<Project>> {
        let root = fs::canonicalize(root).map_err(|_| MosaicError::NotAProject {
            path: root.to_path_buf(),
        })?;
        if !root.is_dir() {
            return Err(MosaicError::NotAProject { path: root });
        }
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.to_string_lossy().into_owned());

        {
            let (g, r) = (git.clone(), root.clone());
            blocking(move || g.open_or_init(&r)).await?;
        }

        let (persist_tx, persist_rx) = mpsc::channel(QUEUE_CAPACITY);
        let (events_tx, _) = broadcast::channel(QUEUE_CAPACITY);
        let state = ProjectState::new(root.clone(), persist_tx, events_tx.clone());
        let status_notify = Arc::new(Notify::new());
        let status_cache = StatusCache::new();

        // Initial load.
        {
            let (st, r) = (state.clone(), root.clone());
            blocking(move || load_everything(&st, &r)).await?;
        }
        {
            let (g, c, st) = (git.clone(), status_cache.clone(), state.clone());
            blocking(move || {
                let s = c.refresh(g.as_ref())?;
                st.set_uncommitted(s.total());
                Ok(())
            })
            .await?;
        }

        let callback = Arc::new(Callback {
            state: state.clone(),
            status_notify: status_notify.clone(),
        });
        let worker =
            PersistWorker::spawn(root.clone(), persist_rx, callback, config.persist.clone());

        let (fs_tx, fs_rx) = mpsc::channel::<FsEvent>(QUEUE_CAPACITY);
        let watcher = WatcherHandle::start(&root, fs_tx)?;
        let cancel = CancellationToken::new();

        let project = Arc::new(Project {
            root,
            name,
            state: state.clone(),
            git: git.clone(),
            status_cache: status_cache.clone(),
            status_notify: status_notify.clone(),
            events_tx,
            worker: tokio::sync::Mutex::new(Some(worker)),
            watcher: parking_lot::Mutex::new(Some(watcher)),
            tasks: parking_lot::Mutex::new(Vec::new()),
            cancel: cancel.clone(),
        });
        let handles = tasks::spawn_all(
            state,
            git,
            status_cache,
            status_notify,
            fs_rx,
            cancel,
            &config,
        );
        *project.tasks.lock() = handles;
        Ok(project)
    }

    /// Absolute root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The in-memory store.
    pub fn state(&self) -> &Arc<ProjectState> {
        &self.state
    }

    /// Subscribes to domain events.
    pub fn subscribe(&self) -> broadcast::Receiver<DomainEvent> {
        self.events_tx.subscribe()
    }

    /// Current snapshot (tree, counters, branch).
    pub async fn info(&self) -> MosaicResult<ProjectInfo> {
        let branch = match self.status_cache.get() {
            Some(s) => s.branch,
            None => self.status().await?.branch,
        };
        Ok(ProjectInfo {
            path: self.root.clone(),
            name: self.name.clone(),
            branch,
            tree: self.state.tree(),
            dirty: self.state.dirty_summary(),
        })
    }

    /// Writes everything pending to disk; returns the first error since the last flush.
    pub async fn flush(&self) -> MosaicResult<()> {
        let guard = self.worker.lock().await;
        match guard.as_ref() {
            Some(w) => w.flush().await,
            None => Err(MosaicError::NoProjectOpen),
        }
    }

    /// Final flush, then stops every background task. The project is closed
    /// even when the flush reports an error (which is then returned).
    pub async fn close(&self) -> MosaicResult<()> {
        self.cancel.cancel();
        drop(self.watcher.lock().take());
        let handles: Vec<JoinHandle<()>> = std::mem::take(&mut *self.tasks.lock());
        for h in handles {
            let _ = h.await;
        }
        let worker = self.worker.lock().await.take();
        match worker {
            Some(w) => w.shutdown().await,
            None => Ok(()),
        }
    }

    /// Forces a full comparison with the disk.
    pub async fn reconcile(&self) -> MosaicResult<ReconcileReport> {
        let st = self.state.clone();
        blocking(move || st.reconcile()).await
    }

    // ---- git ---------------------------------------------------------------------

    /// Recomputes the git status and updates the "uncommitted" counter.
    pub async fn status(&self) -> MosaicResult<GitStatus> {
        let (g, c, st) = (
            self.git.clone(),
            self.status_cache.clone(),
            self.state.clone(),
        );
        blocking(move || {
            let (s, changed) = c.refresh_with_change(g.as_ref())?;
            st.set_uncommitted_status(s.total(), changed);
            Ok(s)
        })
        .await
    }

    /// Lists repository remotes and resolves the effective MosaicPlus default.
    pub async fn remote_config(&self) -> MosaicResult<crate::modules::git::GitRemoteConfig> {
        let g = self.git.clone();
        blocking(move || g.remote_config()).await
    }

    /// Adds a validated repository remote.
    pub async fn add_remote(&self, name: &str, url: &str) -> MosaicResult<()> {
        let (g, name, url) = (self.git.clone(), name.to_string(), url.to_string());
        blocking(move || g.add_remote(&name, &url)).await
    }

    /// Updates a repository remote URL.
    pub async fn set_remote_url(&self, name: &str, url: &str) -> MosaicResult<()> {
        let (g, name, url) = (self.git.clone(), name.to_string(), url.to_string());
        blocking(move || g.set_remote_url(&name, &url)).await
    }

    /// Removes a repository remote and clears a matching default.
    pub async fn remove_remote(&self, name: &str) -> MosaicResult<()> {
        let (g, name) = (self.git.clone(), name.to_string());
        blocking(move || g.remove_remote(&name)).await
    }

    /// Selects an existing remote as the MosaicPlus default.
    pub async fn set_default_remote(&self, name: &str) -> MosaicResult<()> {
        let (g, name) = (self.git.clone(), name.to_string());
        blocking(move || g.set_default_remote(&name)).await
    }

    /// Flushes pending edits, then commits everything.
    pub async fn commit(&self, message: &str, author: &Author) -> MosaicResult<CommitInfo> {
        self.flush().await?;
        let (g, m, a) = (self.git.clone(), message.to_string(), author.clone());
        let info = blocking(move || g.commit(&m, &a)).await?;
        self.status().await?;
        Ok(info)
    }

    /// Paginated history.
    pub async fn log(&self, limit: usize, offset: usize) -> MosaicResult<Vec<CommitInfo>> {
        let g = self.git.clone();
        blocking(move || g.log(limit, offset)).await
    }

    /// Diff between two commits.
    pub async fn diff(&self, from: &CommitId, to: &CommitId) -> MosaicResult<DiffResult> {
        let (g, a, b) = (self.git.clone(), from.clone(), to.clone());
        blocking(move || g.diff(&a, &b)).await
    }

    /// Branches, tags and HEAD.
    pub async fn git_refs(&self) -> MosaicResult<GitRefs> {
        let g = self.git.clone();
        blocking(move || g.refs()).await
    }

    /// Resolves one reference.
    pub async fn resolve_ref(&self, spec: &str) -> MosaicResult<ResolvedRef> {
        let (g, s) = (self.git.clone(), spec.to_string());
        blocking(move || g.resolve_ref(&s)).await
    }

    /// Changes between two snapshots of the repository.
    pub async fn compare(&self, request: &CompareRequest) -> MosaicResult<Comparison> {
        let (g, r) = (self.git.clone(), request.clone());
        blocking(move || g.compare(&r)).await
    }

    /// One file of such a comparison with its patch.
    pub async fn compare_file(
        &self,
        request: &CompareRequest,
        path: &ProjectPath,
    ) -> MosaicResult<FileComparison> {
        let (g, r, p) = (self.git.clone(), request.clone(), path.clone());
        blocking(move || g.compare_file(&r, &p)).await
    }

    /// Commits that touched `path`.
    pub async fn file_history(&self, path: &ProjectPath) -> MosaicResult<Vec<CommitInfo>> {
        let (g, p) = (self.git.clone(), path.clone());
        blocking(move || g.file_history(&p)).await
    }

    /// Content of a file as stored in a commit (no checkout, nothing on disk).
    pub async fn file_at(&self, commit: &CommitId, path: &ProjectPath) -> MosaicResult<String> {
        let (g, c, p) = (self.git.clone(), commit.clone(), path.clone());
        blocking(move || g.file_at(&c, &p)).await
    }

    /// Line authorship.
    pub async fn blame(
        &self,
        path: &ProjectPath,
        range: Option<LineRange>,
    ) -> MosaicResult<Vec<BlameLine>> {
        let (g, p) = (self.git.clone(), path.clone());
        blocking(move || g.blame(&p, range)).await
    }

    /// Exports a commit into a sibling folder `"<project> (version <short id>)"`
    /// (never inside the root, so the watcher and scans never see it). An
    /// existing folder is returned as is.
    pub async fn checkout_parallel(&self, commit: &CommitId) -> MosaicResult<PathBuf> {
        self.flush().await?;
        let short: String = commit.0.chars().take(7).collect();
        let parent = self.root.parent().ok_or_else(|| MosaicError::InvalidPath {
            reason: "the project has no parent directory".into(),
        })?;
        let dest = parent.join(format!("{} (version {short})", self.name));
        if dest.exists() {
            return Ok(dest);
        }
        let (g, c, d) = (self.git.clone(), commit.clone(), dest.clone());
        blocking(move || g.checkout_parallel(&c, &d)).await?;
        Ok(dest)
    }

    /// Restores the working tree to `commit` (after a safety snapshot) and
    /// brings memory back in line with the disk.
    pub async fn restore(&self, commit: &CommitId) -> MosaicResult<()> {
        self.flush().await?;
        let (g, c) = (self.git.clone(), commit.clone());
        blocking(move || g.restore(&c)).await?;
        self.resync_memory().await?;
        self.status().await?;
        Ok(())
    }

    /// Pushes the current branch.
    pub async fn push(&self) -> MosaicResult<PushReport> {
        let g = self.git.clone();
        let report = blocking(move || g.push(GitAuth::None)).await?;
        self.status_notify.notify_one();
        Ok(report)
    }

    /// Pulls and integrates the remote branch, then reconciles memory and
    /// merges any in-memory conflicts into the report.
    pub async fn pull(&self) -> MosaicResult<PullReport> {
        self.flush().await?;
        let g = self.git.clone();
        let mut report = blocking(move || g.pull(GitAuth::None)).await?;
        if report.updated {
            self.resync_memory().await?;
        }
        let mut conflicts = report.conflicts.clone();
        for p in self.state.conflicted_paths() {
            if !conflicts.contains(&p) {
                conflicts.push(p);
            }
        }
        conflicts.sort();
        report.conflicts = conflicts;
        self.status().await?;
        Ok(report)
    }

    async fn resync_memory(&self) -> MosaicResult<()> {
        let st = self.state.clone();
        blocking(move || {
            st.invalidate_disk_stamps();
            st.reconcile().map(|_| ())
        })
        .await
    }

    // ---- import & assets ------------------------------------------------------------

    /// Copies the chosen images into the project folder `folder`.
    pub async fn import_images(
        &self,
        folder: &ProjectPath,
        sources: Vec<PathBuf>,
    ) -> MosaicResult<ImportReport> {
        let (st, folder) = (self.state.clone(), folder.clone());
        let report = blocking(move || import::import_images(&st, &folder, &sources)).await?;
        // Imported files are on disk when this returns, so the preview can read them.
        self.flush().await?;
        Ok(report)
    }

    /// Copies the chosen Markdown documents (and the local images they use)
    /// into the project folder `folder`.
    pub async fn import_markdown(
        &self,
        folder: &ProjectPath,
        sources: Vec<PathBuf>,
    ) -> MosaicResult<ImportReport> {
        let (st, folder) = (self.state.clone(), folder.clone());
        let report = blocking(move || import::import_markdown(&st, &folder, &sources)).await?;
        self.flush().await?;
        Ok(report)
    }

    /// An image of the project as the preview shows it.
    pub async fn read_asset(&self, path: &ProjectPath) -> MosaicResult<AssetData> {
        let (st, path) = (self.state.clone(), path.clone());
        blocking(move || import::read_asset(&st, &path)).await
    }

    // ---- export ------------------------------------------------------------------

    /// Exports in the requested format. Documents come from memory (unsaved
    /// edits included); images are read from disk after a flush.
    pub async fn export(
        &self,
        mut options: ExportOptions,
        format: ExportFormat,
    ) -> MosaicResult<ExportReport> {
        options.format = format;
        // Images are read from disk (they are not held in memory): make sure
        // pending imports and moves have landed before looking for them.
        self.flush().await?;
        let st = self.state.clone();
        blocking(move || export::export(&st, &options)).await
    }
}

/// Scans the disk and loads everything loadable into `state` (clean).
fn load_everything(state: &ProjectState, root: &Path) -> MosaicResult<()> {
    let scan = fs::scan_tree(
        root,
        &ScanOptions {
            respect_gitignore: true,
            max_depth: None,
        },
    )?;
    let mut entries = Vec::new();
    for d in &scan {
        if d.kind == EntryKind::File && is_loadable_path(&d.path) {
            match load_populated(root, &d.path) {
                Ok(e) => entries.push(e),
                Err(e) => tracing::warn!("skipping {}: {e}", d.path),
            }
        }
    }
    state.populate(entries)?;
    state.set_tree(scan);
    Ok(())
}
