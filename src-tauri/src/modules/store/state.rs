use super::conflict::{decide, ExternalDecision};
use super::events::{DomainEvent, ExternalKind};
use super::files::{FileEntry, FileEntrySnapshot};
use crate::modules::canvas::CanvasMeta;
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::fs::{hash_bytes, hash_file, read_with_limit, scan_tree, Blake3Hash, Encoding, FsEvent, ScanOptions};
use crate::modules::paths::{DirEntry, EntryKind, ProjectPath};
use crate::modules::persist::{PersistCommand, PersistError};
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::time::SystemTime;
use tokio::sync::{broadcast, mpsc};

pub struct ProjectState {
    root: PathBuf,
    files: DashMap<ProjectPath, FileEntry>,
    canvases: DashMap<ProjectPath, CanvasMeta>,
    tree: RwLock<Vec<DirEntry>>,
    persist_tx: mpsc::Sender<PersistCommand>,
    events_tx: broadcast::Sender<DomainEvent>,
    dirty_counter: AtomicUsize,
    in_flight_counter: AtomicUsize,
    uncommitted_counter: AtomicUsize,
}

pub struct PopulatedEntry {
    pub path: ProjectPath,
    pub content: String,
    pub hash: Blake3Hash,
    pub encoding: Encoding,
    pub modified: SystemTime,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct DirtySummary {
    pub pending_writes: usize,
    pub in_flight: usize,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ReconcileReport {
    pub scanned: usize,
    pub drift_resolved: usize,
    pub conflicts: usize,
}

#[derive(Clone, Debug)]
pub struct PersistErrorSnapshot {
    pub path: Option<ProjectPath>,
    pub kind: String,
    pub message: String,
}

impl From<PersistError> for PersistErrorSnapshot {
    fn from(error: PersistError) -> Self {
        Self {
            path: error.path,
            kind: format!("{:?}", error.kind),
            message: error.message,
        }
    }
}

impl ProjectState {
    pub fn new(
        root: PathBuf,
        persist_tx: mpsc::Sender<PersistCommand>,
        events_tx: broadcast::Sender<DomainEvent>,
    ) -> Arc<Self> {
        Arc::new(Self {
            root,
            files: DashMap::new(),
            canvases: DashMap::new(),
            tree: RwLock::new(Vec::new()),
            persist_tx,
            events_tx,
            dirty_counter: AtomicUsize::new(0),
            in_flight_counter: AtomicUsize::new(0),
            uncommitted_counter: AtomicUsize::new(0),
        })
    }

    pub fn read_file(&self, path: &ProjectPath) -> Option<String> {
        self.files.get(path).map(|entry| entry.content.clone())
    }

    pub fn file_snapshot(&self, path: &ProjectPath) -> Option<FileEntrySnapshot> {
        self.files.get(path).map(|entry| FileEntrySnapshot::from(entry.value()))
    }

    pub fn list_dir(&self, dir: &ProjectPath) -> Vec<DirEntry> {
        let tree = self.tree.read().unwrap_or_else(|poisoned| poisoned.into_inner());
        tree.iter().filter(|entry| {
            entry.path.parent_folder().as_ref() == Some(dir)
                || (dir.as_path().as_os_str().is_empty() && entry.path.parent_folder().is_none())
        }).cloned().collect()
    }

    pub fn tree(&self) -> Vec<DirEntry> {
        self.tree.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    pub fn get_canvas(&self, folder: &ProjectPath) -> Option<CanvasMeta> {
        self.canvases.get(folder).map(|entry| entry.value().clone())
    }

    pub fn contains(&self, path: &ProjectPath) -> bool {
        self.files.contains_key(path)
    }

    pub fn write_file(&self, path: &ProjectPath, content: String) -> MosaicResult<()> {
        let new_hash = hash_bytes(content.as_bytes());
        let baseline = if let Some(mut entry) = self.files.get_mut(path) {
            let baseline = entry.on_disk_hash;
            let was_dirty = entry.dirty;
            entry.content = content.clone();
            entry.content_hash = new_hash;
            entry.encoding = Encoding::Utf8;
            entry.dirty = true;
            entry.modified = SystemTime::now();
            if !was_dirty {
                self.dirty_counter.fetch_add(1, Ordering::Relaxed);
            }
            baseline
        } else {
            self.dirty_counter.fetch_add(1, Ordering::Relaxed);
            let baseline = hash_bytes(&[]);
            self.files.insert(path.clone(), FileEntry {
                path: path.clone(),
                content: content.clone(),
                on_disk_hash: baseline,
                content_hash: new_hash,
                encoding: Encoding::Utf8,
                modified: SystemTime::now(),
                dirty: true,
            });
            baseline
        };
        self.emit(DomainEvent::DirtyChanged { count: self.dirty_counter.load(Ordering::Relaxed) });
        let size = self.files.get(path).map(|entry| entry.content.len() as u64).unwrap_or(0);
        self.upsert_tree_entry(path, size, EntryKind::File);
        self.enqueue(PersistCommand::Write {
            path: path.clone(),
            content_hash: baseline,
            snapshot: Arc::new(content),
        })
    }

    pub fn create_file(&self, path: &ProjectPath) -> MosaicResult<()> {
        if self.contains(path) {
            return Err(MosaicError::internal("file already exists"));
        }
        self.write_file(path, String::new())
    }

    pub fn rename(&self, from: &ProjectPath, to: &ProjectPath) -> MosaicResult<()> {
        if from == to {
            return Ok(());
        }

        let tree_snapshot = self.tree();
        let source_exists = tree_snapshot.iter().any(|entry| entry.path.starts_with(from))
            || self.files.iter().any(|entry| entry.key().starts_with(from))
            || self.canvases.iter().any(|entry| entry.key().starts_with(from));
        if !source_exists {
            return Err(MosaicError::internal("source does not exist"));
        }
        let destination_exists = tree_snapshot.iter().any(|entry| entry.path.starts_with(to))
            || self.files.iter().any(|entry| entry.key().starts_with(to))
            || self.canvases.iter().any(|entry| entry.key().starts_with(to));
        if destination_exists {
            return Err(MosaicError::internal("destination already exists"));
        }

        let mut moved_files = Vec::new();
        for entry in self.files.iter() {
            if entry.key().starts_with(from) {
                let suffix = entry.key().as_path().strip_prefix(from.as_path())
                    .map_err(|error| MosaicError::internal(error.to_string()))?;
                let target = ProjectPath::new(to.as_path().join(suffix))?;
                moved_files.push((entry.key().clone(), target, entry.value().clone()));
            }
        }

        let mut moved_canvases = Vec::new();
        for entry in self.canvases.iter() {
            if entry.key().starts_with(from) {
                let suffix = entry.key().as_path().strip_prefix(from.as_path())
                    .map_err(|error| MosaicError::internal(error.to_string()))?;
                let target = ProjectPath::new(to.as_path().join(suffix))?;
                moved_canvases.push((entry.key().clone(), target, entry.value().clone()));
            }
        }

        self.enqueue(PersistCommand::Rename { from: from.clone(), to: to.clone() })?;

        let mut dirty_writes = Vec::new();
        for (old, new, mut value) in moved_files {
            self.files.remove(&old);
            value.path = new.clone();
            if value.dirty {
                dirty_writes.push(PersistCommand::Write {
                    path: new.clone(),
                    content_hash: value.on_disk_hash,
                    snapshot: Arc::new(value.content.clone()),
                });
            }
            self.files.insert(new, value);
        }
        for (old, new, mut canvas) in moved_canvases {
            self.canvases.remove(&old);
            canvas.folder = new.clone();
            self.canvases.insert(new, canvas);
        }
        self.rewrite_tree_prefix(from, to)?;
        for command in dirty_writes {
            self.enqueue(command)?;
        }
        self.emit(DomainEvent::TreeChanged);
        Ok(())
    }

    pub fn delete(&self, path: &ProjectPath) -> MosaicResult<()> {
        let exists_in_tree = self.tree().iter().any(|entry| entry.path.starts_with(path));
        let exists_in_memory = self.files.iter().any(|entry| entry.key().starts_with(path))
            || self.canvases.iter().any(|entry| entry.key().starts_with(path));
        if !exists_in_tree && !exists_in_memory {
            return Err(MosaicError::internal("path does not exist"));
        }

        self.enqueue(PersistCommand::Delete { path: path.clone() })?;
        let keys: Vec<_> = self.files.iter()
            .filter(|entry| entry.key().starts_with(path))
            .map(|entry| entry.key().clone())
            .collect();
        for key in keys {
            if let Some((_, entry)) = self.files.remove(&key) {
                if entry.dirty {
                    self.dirty_counter.fetch_sub(1, Ordering::Relaxed);
                }
            }
        }
        let canvases: Vec<_> = self.canvases.iter()
            .filter(|entry| entry.key().starts_with(path))
            .map(|entry| entry.key().clone())
            .collect();
        for key in canvases {
            self.canvases.remove(&key);
        }
        {
            let mut tree = self.tree.write().unwrap_or_else(|poisoned| poisoned.into_inner());
            tree.retain(|entry| !entry.path.starts_with(path));
        }
        self.emit(DomainEvent::TreeChanged);
        self.emit(DomainEvent::DirtyChanged { count: self.dirty_counter.load(Ordering::Relaxed) });
        Ok(())
    }

    pub fn save_canvas(&self, folder: &ProjectPath, mut meta: CanvasMeta) -> MosaicResult<()> {
        meta.validate(&|path| self.contains(path))?;
        meta.folder = folder.clone();
        let bytes = meta.to_json()?;
        let content = String::from_utf8(bytes).map_err(|error| MosaicError::internal(error.to_string()))?;
        let existed = self.canvases.contains_key(folder);
        let metadata_path = folder.join_file(&format!("{}.json", folder.file_name()))?;
        self.canvases.insert(folder.clone(), meta);
        self.write_file(&metadata_path, content)?;
        if !existed {
            self.emit(DomainEvent::TreeChanged);
        }
        Ok(())
    }

    pub fn populate(&self, entries: Vec<PopulatedEntry>) -> MosaicResult<()> {
        for populated in entries {
            let path = populated.path.clone();
            let content_hash = hash_bytes(populated.content.as_bytes());
            self.files.insert(path.clone(), FileEntry {
                path: path.clone(),
                content: populated.content.clone(),
                on_disk_hash: populated.hash,
                content_hash,
                encoding: populated.encoding,
                modified: populated.modified,
                dirty: false,
            });
            if let Some(folder) = path.to_canvas_folder() {
                if let Ok(meta) = CanvasMeta::from_json(populated.content.as_bytes(), folder.clone()) {
                    self.canvases.insert(folder, meta);
                }
            }
        }
        Ok(())
    }

    pub fn set_tree(&self, entries: Vec<DirEntry>) {
        *self.tree.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = entries;
    }

    pub fn on_persist_completed(&self, path: &ProjectPath, hash: Blake3Hash) {
        let mut completed = false;
        if let Some(mut entry) = self.files.get_mut(path) {
            if entry.content_hash == hash && entry.dirty {
                entry.on_disk_hash = hash;
                entry.dirty = false;
                completed = true;
            }
        }
        if completed {
            self.dirty_counter.fetch_sub(1, Ordering::Relaxed);
            self.emit(DomainEvent::FileSaved { path: path.clone() });
            self.emit(DomainEvent::DirtyChanged { count: self.dirty_counter.load(Ordering::Relaxed) });
        }
    }

    pub fn on_persist_error(&self, _error: PersistErrorSnapshot) {
        // Keep the in-memory snapshot dirty so the user can retry or reconcile it.
    }

    pub fn on_fs_event(&self, event: FsEvent) -> MosaicResult<()> {
        match event {
            FsEvent::Bulk => {}
            FsEvent::Modified(absolute) => {
                if crate::modules::fs::is_dir(&absolute) {
                    self.reconcile()?;
                } else {
                    let path = self.project_relative(&absolute)?;
                    self.apply_external_file(path, false)?;
                }
            }
            FsEvent::Created(absolute) => {
                if crate::modules::fs::is_dir(&absolute) {
                    self.reconcile()?;
                } else {
                    let path = self.project_relative(&absolute)?;
                    self.apply_external_file(path, true)?;
                }
            }
            FsEvent::Removed(absolute) => {
                let path = self.project_relative(&absolute)?;
                let was_directory = self.tree().iter().any(|entry| entry.path == path && entry.kind == EntryKind::Dir);
                if was_directory {
                    self.reconcile()?;
                    return Ok(());
                }
                let entry = self.files.get(&path).map(|item| item.value().clone());
                match decide(entry.as_ref(), None) {
                    ExternalDecision::Conflict(kind) => self.emit(DomainEvent::Conflict { path, kind }),
                    ExternalDecision::Ignore => {
                        self.remove_tree_entry(&path);
                        self.emit(DomainEvent::TreeChanged);
                    }
                    ExternalDecision::Replace => {
                        self.files.remove(&path);
                        if let Some(folder) = path.to_canvas_folder() {
                            self.canvases.remove(&folder);
                        }
                        self.remove_tree_entry(&path);
                        self.emit(DomainEvent::ExternalChange { path, kind: ExternalKind::Removed });
                        self.emit(DomainEvent::TreeChanged);
                    }
                }
            }
            FsEvent::Renamed { .. } => {
                // A rename may target a file or an entire directory. Reconcile
                // the tree once so descendants and canvas metadata move together.
                self.reconcile()?;
            }
        }
        Ok(())
    }

    pub fn reconcile(&self) -> MosaicResult<ReconcileReport> {
        let previous_tree = self.tree();
        let entries = scan_tree(&self.root, &ScanOptions { respect_gitignore: true, max_depth: None })?;
        let file_paths: std::collections::HashSet<_> = entries.iter()
            .filter(|entry| entry.kind == EntryKind::File)
            .map(|entry| entry.path.clone())
            .collect();
        let mut report = ReconcileReport::default();

        for dir_entry in entries.iter().filter(|entry| entry.kind == EntryKind::File) {
            report.scanned += 1;
            let absolute = dir_entry.path.resolve(&self.root);
            let disk_hash = hash_file(&absolute)?;
            let current = self.files.get(&dir_entry.path).map(|entry| entry.value().clone());
            match decide(current.as_ref(), Some(disk_hash)) {
                ExternalDecision::Ignore => {}
                ExternalDecision::Conflict(kind) => {
                    report.conflicts += 1;
                    self.emit(DomainEvent::Conflict { path: dir_entry.path.clone(), kind });
                }
                ExternalDecision::Replace => {
                    let disk = read_with_limit(&absolute, 16 * 1024 * 1024)?;
                    if current.is_some() { report.drift_resolved += 1; }
                    self.populate(vec![PopulatedEntry {
                        path: dir_entry.path.clone(),
                        content: disk.content,
                        hash: disk_hash,
                        encoding: disk.encoding,
                        modified: disk.modified,
                    }])?;
                    self.emit(DomainEvent::ExternalChange {
                        path: dir_entry.path.clone(),
                        kind: if current.is_some() { ExternalKind::Modified } else { ExternalKind::Created },
                    });
                }
            }
        }

        let known: Vec<_> = self.files.iter().map(|entry| entry.key().clone()).collect();
        for path in known {
            if !file_paths.contains(&path) {
                let entry = self.files.get(&path).map(|item| item.value().clone());
                match decide(entry.as_ref(), None) {
                    ExternalDecision::Conflict(kind) => {
                        report.conflicts += 1;
                        self.emit(DomainEvent::Conflict { path, kind });
                    }
                    ExternalDecision::Replace => {
                        self.files.remove(&path);
                        if let Some(folder) = path.to_canvas_folder() {
                            self.canvases.remove(&folder);
                        }
                        report.drift_resolved += 1;
                        self.emit(DomainEvent::ExternalChange { path, kind: ExternalKind::Removed });
                    }
                    ExternalDecision::Ignore => {}
                }
            }
        }
        self.set_tree(entries.clone());
        if previous_tree != entries {
            self.emit(DomainEvent::TreeChanged);
        }
        Ok(report)
    }

    pub fn dirty_summary(&self) -> DirtySummary {
        DirtySummary {
            pending_writes: self.dirty_counter.load(Ordering::Relaxed),
            in_flight: self.in_flight_counter.load(Ordering::Relaxed),
        }
    }

    pub fn set_uncommitted(&self, count: usize) {
        let previous = self.uncommitted_counter.swap(count, Ordering::Relaxed);
        if previous != count {
            self.emit(DomainEvent::UncommittedChanged { count });
        }
    }

    fn enqueue(&self, command: PersistCommand) -> MosaicResult<()> {
        self.persist_tx.try_send(command)
            .map_err(|error| MosaicError::internal(format!("persistence queue unavailable: {error}")))
    }

    fn emit(&self, event: DomainEvent) {
        let _ = self.events_tx.send(event);
    }

    fn project_relative(&self, absolute: &Path) -> MosaicResult<ProjectPath> {
        let relative = absolute.strip_prefix(&self.root)
            .map_err(|_| MosaicError::InvalidPath { reason: "filesystem event is outside project root".into() })?;
        ProjectPath::new(relative)
    }

    fn apply_external_file(&self, path: ProjectPath, created: bool) -> MosaicResult<()> {
        let absolute = path.resolve(&self.root);
        let disk_hash = hash_file(&absolute)?;
        let current = self.files.get(&path).map(|entry| entry.value().clone());
        match decide(current.as_ref(), Some(disk_hash)) {
            ExternalDecision::Ignore => {}
            ExternalDecision::Conflict(kind) => self.emit(DomainEvent::Conflict { path, kind }),
            ExternalDecision::Replace => {
                let disk = read_with_limit(&absolute, 16 * 1024 * 1024)?;
                let size = disk.size;
                let modified = disk.modified;
                self.populate(vec![PopulatedEntry {
                    path: path.clone(),
                    content: disk.content,
                    hash: disk_hash,
                    encoding: disk.encoding,
                    modified,
                }])?;
                self.upsert_tree_entry(&path, size, EntryKind::File);
                self.emit(DomainEvent::ExternalChange {
                    path: path.clone(),
                    kind: if created && current.is_none() { ExternalKind::Created } else { ExternalKind::Modified },
                });
                self.emit(DomainEvent::TreeChanged);
            }
        }
        Ok(())
    }

    fn remove_tree_entry(&self, path: &ProjectPath) {
        let mut tree = self.tree.write().unwrap_or_else(|poisoned| poisoned.into_inner());
        tree.retain(|entry| entry.path != *path);
    }

    fn upsert_tree_entry(&self, path: &ProjectPath, size: u64, kind: EntryKind) {
        let mut tree = self.tree.write().unwrap_or_else(|poisoned| poisoned.into_inner());
        let modified = SystemTime::now();
        if let Some(entry) = tree.iter_mut().find(|entry| entry.path == *path) {
            entry.size = size;
            entry.modified = modified;
            entry.kind = kind;
        } else {
            tree.push(DirEntry { path: path.clone(), kind, size, modified });
            tree.sort_by(|a, b| a.path.as_path().cmp(b.path.as_path()));
        }
    }

    fn rewrite_tree_prefix(&self, from: &ProjectPath, to: &ProjectPath) -> MosaicResult<()> {
        let mut tree = self.tree.write().unwrap_or_else(|poisoned| poisoned.into_inner());
        for entry in tree.iter_mut() {
            if entry.path.starts_with(from) {
                let suffix = entry.path.as_path().strip_prefix(from.as_path())
                    .map_err(|error| MosaicError::internal(error.to_string()))?;
                entry.path = ProjectPath::new(to.as_path().join(suffix))?;
            }
        }
        tree.sort_by(|a, b| a.path.as_path().cmp(b.path.as_path()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn write_and_persist_cycle_updates_dirty_state() {
        let dir = tempfile::tempdir().unwrap();
        let (persist_tx, mut persist_rx) = mpsc::channel(8);
        let (events_tx, _) = broadcast::channel(16);
        let state = ProjectState::new(dir.path().to_path_buf(), persist_tx, events_tx);
        let path = ProjectPath::new("chapter.md").unwrap();
        state.write_file(&path, "hello".into()).unwrap();
        assert_eq!(state.dirty_summary().pending_writes, 1);
        let command = persist_rx.recv().await.unwrap();
        let PersistCommand::Write { snapshot, .. } = command else { panic!("expected write") };
        let hash = hash_bytes(snapshot.as_bytes());
        state.on_persist_completed(&path, hash);
        assert_eq!(state.dirty_summary().pending_writes, 0);
    }

    #[test]
    fn read_path_never_requires_disk() {
        let dir = tempfile::tempdir().unwrap();
        let (persist_tx, _rx) = mpsc::channel(8);
        let (events_tx, _) = broadcast::channel(8);
        let state = ProjectState::new(dir.path().to_path_buf(), persist_tx, events_tx);
        assert_eq!(state.read_file(&ProjectPath::new("missing.md").unwrap()), None);
    }
}
