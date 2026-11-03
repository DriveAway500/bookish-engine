use super::orchestrator::ProjectInner;
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::fs::{read_with_limit, scan_tree, FsEvent, ScanOptions, WatcherHandle};
use crate::modules::git::{Git2Backend, GitBackend};
use crate::modules::paths::{EntryKind, ProjectPath};
use crate::modules::persist::{PersistCallback, PersistCommand, PersistError, PersistOptions, PersistWorker};
use crate::modules::store::{DomainEvent, PersistErrorSnapshot, PopulatedEntry, ProjectState};
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::Duration;
use tokio::sync::{broadcast, mpsc, watch, Mutex};

#[derive(Clone)]
pub struct ProjectHandle {
    pub(super) inner: Arc<ProjectInner>,
}

impl ProjectHandle {
    pub async fn open(root: PathBuf, events_tx: broadcast::Sender<DomainEvent>) -> MosaicResult<Self> {
        if !crate::modules::fs::is_dir(&root) {
            return Err(MosaicError::NotAProject { path: root });
        }
        Self::initialize(root, events_tx, false).await
    }

    pub async fn create(root: PathBuf, events_tx: broadcast::Sender<DomainEvent>) -> MosaicResult<Self> {
        crate::modules::fs::create_dir_all(&root)?;
        let entries = scan_tree(&root, &ScanOptions { respect_gitignore: false, max_depth: None })?;
        if !entries.is_empty() {
            return Err(MosaicError::internal("project directory must be empty"));
        }
        Self::initialize(root, events_tx, true).await
    }

    async fn initialize(
        root: PathBuf,
        events_tx: broadcast::Sender<DomainEvent>,
        empty: bool,
    ) -> MosaicResult<Self> {
        let tree = if empty { Vec::new() } else {
            scan_tree(&root, &ScanOptions { respect_gitignore: true, max_depth: None })?
        };
        let (persist_tx, persist_rx) = mpsc::channel::<PersistCommand>(256);
        let state = ProjectState::new(root.clone(), persist_tx, events_tx.clone());

        if !empty {
            let mut populated = Vec::new();
            for entry in tree.iter().filter(|entry| entry.kind == EntryKind::File) {
                let is_markdown = entry.path.extension() == Some("md");
                let is_canvas_json = entry.path.to_canvas_folder().is_some();
                if !is_markdown && !is_canvas_json { continue; }
                let absolute = entry.path.resolve(&root);
                let read = read_with_limit(&absolute, 16 * 1024 * 1024)?;
                if matches!(read.encoding, crate::modules::fs::Encoding::Binary) { continue; }
                populated.push(PopulatedEntry {
                    path: entry.path.clone(),
                    content: read.content,
                    hash: read.hash,
                    encoding: read.encoding,
                    modified: read.modified,
                });
            }
            state.populate(populated)?;
            state.set_tree(tree);
        }

        let git_impl = Arc::new(Git2Backend::new());
        git_impl.open_or_init(&root)?;
        let git: Arc<dyn GitBackend> = git_impl;
        let status_cache = crate::modules::git::StatusCache::new();

        let callback: Arc<dyn PersistCallback> = Arc::new(StatePersistCallback {
            state: Arc::downgrade(&state),
        });
        let worker = PersistWorker::spawn(root.clone(), persist_rx, callback, PersistOptions::default());

        let (fs_tx, mut fs_rx) = mpsc::channel(256);
        let watcher = WatcherHandle::start(&root, fs_tx)?;
        let (shutdown_tx, shutdown_rx) = watch::channel(false);

        let state_for_watcher = Arc::downgrade(&state);
        let mut watcher_shutdown = shutdown_rx.clone();
        let watcher_task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    changed = watcher_shutdown.changed() => {
                        if changed.is_err() || *watcher_shutdown.borrow() { break; }
                    }
                    event = fs_rx.recv() => {
                        let Some(event) = event else { break };
                        let Some(state) = state_for_watcher.upgrade() else { break };
                        match event {
                            FsEvent::Bulk => { let _ = state.reconcile(); }
                            other => { let _ = state.on_fs_event(other); }
                        }
                    }
                }
            }
        });

        let reconcile_state = Arc::downgrade(&state);
        let mut reconcile_shutdown = shutdown_rx.clone();
        let reconcile_task = tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(30));
            interval.tick().await;
            loop {
                tokio::select! {
                    _ = interval.tick() => {
                        if let Some(state) = reconcile_state.upgrade() {
                            let _ = state.reconcile();
                        } else { break; }
                    }
                    changed = reconcile_shutdown.changed() => {
                        if changed.is_err() || *reconcile_shutdown.borrow() { break; }
                    }
                }
            }
        });

        let status_cache_for_task = Arc::clone(&status_cache);
        let git_for_task = Arc::clone(&git);
        let state_for_status = Arc::downgrade(&state);
        let mut status_shutdown = shutdown_rx;
        let status_task = tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(10));
            interval.tick().await;
            loop {
                tokio::select! {
                    _ = interval.tick() => {
                        if status_cache_for_task.get().is_none() {
                            if let Ok(status) = status_cache_for_task.refresh(git_for_task.as_ref()) {
                                if let Some(state) = state_for_status.upgrade() {
                                    state.set_uncommitted(status.modified.len() + status.added.len() + status.deleted.len() + status.untracked.len());
                                }
                            }
                        }
                    }
                    changed = status_shutdown.changed() => {
                        if changed.is_err() || *status_shutdown.borrow() { break; }
                    }
                }
            }
        });

        let inner = ProjectInner {
            root,
            state,
            git,
            status_cache,
            events_tx,
            worker: Mutex::new(Some(worker)),
            watcher: std::sync::Mutex::new(Some(watcher)),
            shutdown_tx,
            background: std::sync::Mutex::new(vec![watcher_task, reconcile_task, status_task]),
        };
        Ok(Self { inner: Arc::new(inner) })
    }

    pub async fn close(self) -> MosaicResult<()> {
        self.inner.close().await
    }

    pub fn state(&self) -> &Arc<ProjectState> { &self.inner.state }
    pub fn git(&self) -> &Arc<dyn GitBackend> { &self.inner.git }

    pub async fn commit(&self, message: &str, author: crate::modules::git::Author) -> MosaicResult<crate::modules::git::CommitInfo> {
        self.flush().await?;
        let result = self.inner.git.commit(message, &author)?;
        self.inner.status_cache.invalidate();
        self.inner.state.set_uncommitted(0);
        Ok(result)
    }

    pub async fn flush(&self) -> MosaicResult<()> {
        let worker = self.inner.worker.lock().await;
        match worker.as_ref() {
            Some(worker) => worker.flush().await,
            None => Ok(()),
        }
    }

    pub async fn checkout_parallel(&self, commit: &crate::modules::git::CommitId) -> MosaicResult<PathBuf> {
        self.flush().await?;
        let name = self.inner.root.file_name().and_then(|value| value.to_str()).unwrap_or("project");
        let short = &commit.0[..commit.0.len().min(8)];
        let dest = self.inner.root.with_file_name(format!("{name}-worktree-{short}"));
        self.inner.git.checkout_parallel(commit, &dest)?;
        Ok(dest)
    }

    pub async fn restore(&self, commit: &crate::modules::git::CommitId) -> MosaicResult<()> {
        self.flush().await?;
        self.inner.git.restore(commit)?;
        self.inner.state.reconcile()?;
        self.inner.status_cache.invalidate();
        Ok(())
    }

    pub async fn push(&self, remote: &str, auth: crate::modules::git::GitAuth) -> MosaicResult<crate::modules::git::PushReport> {
        self.flush().await?;
        let result = self.inner.git.push(remote, auth)?;
        self.inner.status_cache.invalidate();
        Ok(result)
    }

    pub async fn pull(&self, remote: &str, auth: crate::modules::git::GitAuth) -> MosaicResult<crate::modules::git::PullReport> {
        self.flush().await?;
        let mut result = self.inner.git.pull(remote, auth)?;
        self.inner.status_cache.invalidate();
        let mut events = self.inner.events_tx.subscribe();
        self.inner.state.reconcile()?;
        let mut conflict_paths = Vec::new();
        loop {
            match events.try_recv() {
                Ok(DomainEvent::Conflict { path, .. }) => conflict_paths.push(path),
                Ok(_) => {}
                Err(broadcast::error::TryRecvError::Lagged(_)) => continue,
                Err(broadcast::error::TryRecvError::Empty | broadcast::error::TryRecvError::Closed) => break,
            }
        }
        conflict_paths.sort();
        conflict_paths.dedup();
        for path in conflict_paths {
            if !result.conflicts.contains(&path) {
                result.conflicts.push(path);
            }
        }
        Ok(result)
    }

    pub fn status(&self) -> MosaicResult<crate::modules::git::GitStatus> {
        let status = match self.inner.status_cache.get() {
            Some(status) => status,
            None => self.inner.status_cache.refresh(self.inner.git.as_ref())?,
        };
        self.inner.state.set_uncommitted(
            status.modified.len() + status.added.len() + status.deleted.len() + status.untracked.len(),
        );
        Ok(status)
    }
}

struct StatePersistCallback {
    state: Weak<ProjectState>,
}

impl PersistCallback for StatePersistCallback {
    fn on_saved(&self, path: ProjectPath, hash: crate::modules::fs::Blake3Hash) {
        if let Some(state) = self.state.upgrade() {
            state.on_persist_completed(&path, hash);
        }
    }

    fn on_error(&self, error: PersistError) {
        if let Some(state) = self.state.upgrade() {
            state.on_persist_error(PersistErrorSnapshot::from(error));
        }
    }
}

