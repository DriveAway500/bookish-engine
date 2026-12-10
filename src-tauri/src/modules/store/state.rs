use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use dashmap::DashMap;
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, mpsc};

use super::conflict::FileState;
use super::events::DomainEvent;
use crate::modules::canvas::CanvasMeta;
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::fs::{self, Blake3Hash, Encoding};
use crate::modules::paths::{layout, DirEntry, EntryKind, ProjectPath};
use crate::modules::persist::{PersistCommand, PersistError, PersistErrorKind};

/// Largest file loaded into memory as editable (5 MiB).
pub const MAX_LOAD_BYTES: u64 = 5 * 1024 * 1024;
const WRITE_RETRY_DELAY: std::time::Duration = std::time::Duration::from_secs(5);

/// Whether a path is loaded into the store: the author's `.md` pieces, plus the
/// files the app keeps in `.mosaicplus/` (book settings and canvases).
pub fn is_loadable_path(path: &ProjectPath) -> bool {
    if layout::is_app_path(path) {
        layout::is_app_data(path)
    } else {
        matches!(path.extension(), Some("md"))
    }
}

/// How to settle a conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    /// Keep the in-memory buffer and overwrite the disk.
    KeepMine,
    /// Discard the buffer and reload from disk.
    TakeTheirs,
}

/// A file read from disk, ready for [`ProjectState::populate`].
#[derive(Debug, Clone)]
pub struct PopulatedEntry {
    /// Project path.
    pub path: ProjectPath,
    /// Decoded content (empty for binary / too large).
    pub content: String,
    /// Raw-bytes hash.
    pub hash: Blake3Hash,
    /// Encoding classification.
    pub encoding: Encoding,
    /// Modification time.
    pub modified: SystemTime,
    /// Size in bytes.
    pub size: u64,
}

/// Read-only view of one entry.
#[derive(Debug, Clone)]
pub struct FileEntrySnapshot {
    /// Project path.
    pub path: ProjectPath,
    /// In-memory content.
    pub content: String,
    /// Hash last known to be on disk (`None` = never saved).
    pub on_disk_hash: Option<Blake3Hash>,
    /// Has unsaved edits.
    pub dirty: bool,
    /// Collides with the disk.
    pub conflicted: bool,
    /// Cannot be edited (binary, lossy, too large).
    pub read_only: bool,
}

/// Save-queue counters. `pending_writes` = files with unsaved changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirtySummary {
    /// Files whose memory differs from disk.
    pub pending_writes: usize,
    /// Files with a write queued in the persistence worker.
    pub in_flight: usize,
}

/// Result of [`ProjectState::reconcile`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconcileReport {
    /// Loaded files examined.
    pub scanned: usize,
    /// Differences silently resolved.
    pub drift_resolved: usize,
    /// Files currently in conflict.
    pub conflicts: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Mode {
    Editable,
    ReadOnly(String),
}

pub(super) struct FileEntry {
    pub content: Arc<String>,
    pub content_hash: Blake3Hash,
    pub on_disk_hash: Option<Blake3Hash>,
    pub size: u64,
    pub modified: SystemTime,
    pub state: FileState,
    pub in_flight: bool,
    pub needs_enqueue: bool,
    pub retry_at: Option<Instant>,
    pub mode: Mode,
}

impl FileEntry {
    pub fn flags(&self) -> (bool, bool) {
        (self.state != FileState::Clean, self.in_flight)
    }

    pub fn from_populated(p: PopulatedEntry) -> Self {
        let mode = match p.encoding {
            Encoding::Utf8 => Mode::Editable,
            Encoding::LossyUtf8 => Mode::ReadOnly("file is not valid UTF-8".into()),
            Encoding::Binary => Mode::ReadOnly("file is binary or too large".into()),
        };
        Self {
            content: Arc::new(p.content),
            content_hash: p.hash,
            on_disk_hash: Some(p.hash),
            size: p.size,
            modified: p.modified,
            state: FileState::Clean,
            in_flight: false,
            needs_enqueue: false,
            retry_at: None,
            mode,
        }
    }
}

/// Reads one file into a [`PopulatedEntry`]. Files over [`MAX_LOAD_BYTES`]
/// are returned read-only with empty content.
pub fn load_populated(root: &Path, path: &ProjectPath) -> MosaicResult<PopulatedEntry> {
    let abs = path.resolve(root);
    match fs::read_with_limit(&abs, MAX_LOAD_BYTES) {
        Ok(r) => Ok(PopulatedEntry {
            path: path.clone(),
            content: r.content,
            hash: r.hash,
            encoding: r.encoding,
            modified: r.modified,
            size: r.size,
        }),
        Err(MosaicError::Unsupported { .. }) => {
            let (size, modified) = fs::file_meta(&abs)?;
            Ok(PopulatedEntry {
                path: path.clone(),
                content: String::new(),
                hash: fs::hash_file(&abs)?,
                encoding: Encoding::Binary,
                modified,
                size,
            })
        }
        Err(e) => Err(e),
    }
}

/// The in-memory project: files, canvases, tree, counters and the queues that
/// connect it to persistence and to the frontend.
pub struct ProjectState {
    pub(super) root: std::path::PathBuf,
    pub(super) files: DashMap<ProjectPath, FileEntry>,
    pub(super) canvases: DashMap<ProjectPath, CanvasMeta>,
    pub(super) tree: RwLock<BTreeMap<ProjectPath, DirEntry>>,
    pub(super) persist_tx: mpsc::Sender<PersistCommand>,
    pub(super) events_tx: broadcast::Sender<DomainEvent>,
    /// Structural commands that hit a full queue, kept in order.
    pub(super) deferred: Mutex<VecDeque<PersistCommand>>,
    dirty: AtomicUsize,
    in_flight: AtomicUsize,
    uncommitted: AtomicUsize,
}

impl ProjectState {
    /// Creates an empty state for `root`.
    pub fn new(
        root: std::path::PathBuf,
        persist_tx: mpsc::Sender<PersistCommand>,
        events_tx: broadcast::Sender<DomainEvent>,
    ) -> Arc<Self> {
        Arc::new(Self {
            root,
            files: DashMap::new(),
            canvases: DashMap::new(),
            tree: RwLock::new(BTreeMap::new()),
            persist_tx,
            events_tx,
            deferred: Mutex::new(VecDeque::new()),
            dirty: AtomicUsize::new(0),
            in_flight: AtomicUsize::new(0),
            uncommitted: AtomicUsize::new(0),
        })
    }

    // ---- events & counters ---------------------------------------------------

    pub(super) fn emit(&self, ev: DomainEvent) {
        let _ = self.events_tx.send(ev); // no receivers is fine
    }

    pub(super) fn emit_all(&self, evs: Vec<DomainEvent>) {
        for e in evs {
            self.emit(e);
        }
    }

    fn bump(counter: &AtomicUsize, up: bool) -> usize {
        if up {
            counter.fetch_add(1, Ordering::SeqCst) + 1
        } else {
            counter
                .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |v| {
                    Some(v.saturating_sub(1))
                })
                .map(|v| v.saturating_sub(1))
                .unwrap_or(0)
        }
    }

    /// Applies a state transition to the counters; returns the new dirty count
    /// only when it changed (callers emit `DirtyChanged` after dropping guards).
    pub(super) fn account(&self, before: (bool, bool), after: (bool, bool)) -> Option<usize> {
        let mut changed = None;
        if before.0 != after.0 {
            changed = Some(Self::bump(&self.dirty, after.0));
        }
        if before.1 != after.1 {
            Self::bump(&self.in_flight, after.1);
        }
        changed
    }

    pub(super) fn dirty_event(changed: Option<usize>, ev: &mut Vec<DomainEvent>) {
        if let Some(count) = changed {
            ev.push(DomainEvent::DirtyChanged { count });
        }
    }

    /// Inserts or replaces an entry, keeping counters consistent.
    pub(super) fn put_entry(&self, path: ProjectPath, entry: FileEntry) -> Option<usize> {
        let after = entry.flags();
        let before = self
            .files
            .insert(path, entry)
            .map(|old| old.flags())
            .unwrap_or((false, false));
        self.account(before, after)
    }

    /// Removes an entry, keeping counters consistent.
    pub(super) fn take_entry(&self, path: &ProjectPath) -> Option<usize> {
        let (_, old) = self.files.remove(path)?;
        self.account(old.flags(), (false, false))
    }

    // ---- tree helpers ----------------------------------------------------------

    pub(super) fn tree_kind(&self, path: &ProjectPath) -> Option<EntryKind> {
        self.tree.read().get(path).map(|e| e.kind)
    }

    pub(super) fn parent_exists(&self, path: &ProjectPath) -> bool {
        match path.parent_folder() {
            None => false,
            Some(p) if p.is_root() => true,
            Some(p) => self.tree_kind(&p) == Some(EntryKind::Dir),
        }
    }

    pub(super) fn tree_upsert(&self, entry: DirEntry) {
        self.tree.write().insert(entry.path.clone(), entry);
    }

    pub(super) fn tree_touch(&self, path: &ProjectPath, size: u64, modified: SystemTime) {
        let mut t = self.tree.write();
        match t.get_mut(path) {
            Some(e) => {
                e.size = size;
                e.modified = modified;
            }
            None => {
                t.insert(
                    path.clone(),
                    DirEntry {
                        path: path.clone(),
                        kind: EntryKind::File,
                        size,
                        modified,
                    },
                );
            }
        }
    }

    pub(super) fn tree_remove_subtree(&self, path: &ProjectPath) {
        self.tree.write().retain(|k, _| !k.starts_with(path));
    }

    pub(super) fn refresh_canvas(&self, path: &ProjectPath, content: &str) {
        if let Some(folder) = layout::canvas_folder(path) {
            match CanvasMeta::from_json(content.as_bytes(), folder.clone()) {
                Ok(m) => {
                    self.canvases.insert(folder, m);
                }
                Err(e) => {
                    tracing::debug!("canvas metadata {path} is invalid: {e}");
                    self.canvases.remove(&folder);
                }
            }
        }
    }

    // ---- reads (never touch the disk) -----------------------------------------

    /// In-memory content of a loaded file.
    pub fn read_file(&self, path: &ProjectPath) -> Option<String> {
        self.files.get(path).map(|e| e.content.as_ref().clone())
    }

    /// Content plus sync flags.
    pub fn file_snapshot(&self, path: &ProjectPath) -> Option<FileEntrySnapshot> {
        self.files.get(path).map(|e| FileEntrySnapshot {
            path: path.clone(),
            content: e.content.as_ref().clone(),
            on_disk_hash: e.on_disk_hash,
            dirty: e.state != FileState::Clean,
            conflicted: e.state == FileState::Conflicted,
            read_only: matches!(e.mode, Mode::ReadOnly(_)),
        })
    }

    /// Direct children of `dir`, without the app's own `.mosaicplus/` folder.
    pub fn list_dir(&self, dir: &ProjectPath) -> Vec<DirEntry> {
        self.tree
            .read()
            .values()
            .filter(|e| {
                e.path.parent_folder().as_ref() == Some(dir) && !layout::is_app_path(&e.path)
            })
            .cloned()
            .collect()
    }

    /// The author's tree, sorted by path. `.mosaicplus/` is not part of it.
    pub fn tree(&self) -> Vec<DirEntry> {
        self.tree
            .read()
            .values()
            .filter(|e| !layout::is_app_path(&e.path))
            .cloned()
            .collect()
    }

    /// Every known entry, app files included.
    pub(super) fn tree_all(&self) -> Vec<DirEntry> {
        self.tree.read().values().cloned().collect()
    }

    /// Whether `path` is the root or a known directory.
    pub fn is_dir(&self, path: &ProjectPath) -> bool {
        path.is_root() || self.tree_kind(path) == Some(EntryKind::Dir)
    }

    /// Cached canvas of `folder`.
    pub fn get_canvas(&self, folder: &ProjectPath) -> Option<CanvasMeta> {
        self.canvases.get(folder).map(|c| c.clone())
    }

    /// Canvas of `folder`, parsing the metadata entry if it is not cached.
    pub fn load_canvas(&self, folder: &ProjectPath) -> MosaicResult<CanvasMeta> {
        if let Some(m) = self.get_canvas(folder) {
            return Ok(m);
        }
        let meta_path = layout::canvas_file(folder)?;
        let content = self
            .read_file(&meta_path)
            .ok_or_else(|| MosaicError::not_found(meta_path.as_path()))?;
        let meta = CanvasMeta::from_json(content.as_bytes(), folder.clone())?;
        self.canvases.insert(folder.clone(), meta.clone());
        Ok(meta)
    }

    /// Whether `path` is known (file or directory).
    pub fn contains(&self, path: &ProjectPath) -> bool {
        path.is_root() || self.files.contains_key(path) || self.tree.read().contains_key(path)
    }

    /// Paths currently in conflict.
    pub fn conflicted_paths(&self) -> Vec<ProjectPath> {
        let mut v: Vec<ProjectPath> = self
            .files
            .iter()
            .filter(|e| e.state == FileState::Conflicted)
            .map(|e| e.key().clone())
            .collect();
        v.sort();
        v
    }

    // ---- lifecycle -------------------------------------------------------------

    /// Upserts entries as CLEAN (clears dirty/conflict). A canvas JSON that fails
    /// to parse does not fail the call; `load_canvas` reports it later.
    pub fn populate(&self, entries: Vec<PopulatedEntry>) -> MosaicResult<()> {
        let mut ev = Vec::new();
        for p in entries {
            let path = p.path.clone();
            let (size, modified) = (p.size, p.modified);
            let entry = FileEntry::from_populated(p);
            let content = entry.content.clone();
            let changed = self.put_entry(path.clone(), entry);
            Self::dirty_event(changed, &mut ev);
            self.tree_touch(&path, size, modified);
            self.refresh_canvas(&path, &content);
        }
        self.emit_all(ev);
        Ok(())
    }

    /// Drops entries not in `keep` (files that no longer exist on disk).
    pub fn retain_paths(&self, keep: &HashSet<ProjectPath>) {
        let stale: Vec<ProjectPath> = self
            .files
            .iter()
            .filter(|e| !keep.contains(e.key()))
            .map(|e| e.key().clone())
            .collect();
        let mut ev = Vec::new();
        for p in stale {
            let changed = self.take_entry(&p);
            Self::dirty_event(changed, &mut ev);
            if let Some(folder) = layout::canvas_folder(&p) {
                self.canvases.remove(&folder);
            }
        }
        self.emit_all(ev);
    }

    /// Replaces the tree.
    pub fn set_tree(&self, entries: Vec<DirEntry>) {
        let map: BTreeMap<ProjectPath, DirEntry> =
            entries.into_iter().map(|e| (e.path.clone(), e)).collect();
        *self.tree.write() = map;
    }

    // ---- persistence callbacks -------------------------------------------------

    /// A write reached the disk.
    pub fn on_persist_completed(&self, path: &ProjectPath, hash: Blake3Hash) {
        let mut ev = Vec::new();
        let mut known = false;
        let mut changed = None;
        if let Some(mut e) = self.files.get_mut(path) {
            known = true;
            let before = e.flags();
            e.on_disk_hash = Some(hash);
            if hash == e.content_hash {
                e.state = FileState::Clean;
                e.in_flight = false;
                e.needs_enqueue = false;
                e.retry_at = None;
            }
            changed = self.account(before, e.flags());
        }
        if known {
            ev.push(DomainEvent::FileSaved { path: path.clone() });
            Self::dirty_event(changed, &mut ev);
        }
        self.emit_all(ev);
    }

    /// A persistence operation failed or was cancelled.
    pub fn on_persist_error(&self, error: PersistError) {
        let mut ev = vec![DomainEvent::SaveFailed {
            path: error.path.clone(),
            kind: error.kind,
            message: error.message.clone(),
        }];
        if let Some(path) = &error.path {
            if let Some(mut e) = self.files.get_mut(path) {
                let before = e.flags();
                match error.kind {
                    PersistErrorKind::DriftDetected => {
                        e.in_flight = false;
                        e.needs_enqueue = false;
                        if e.state == FileState::Dirty {
                            e.state = FileState::Conflicted;
                            ev.push(DomainEvent::Conflict {
                                path: path.clone(),
                                kind: crate::modules::error::ConflictKind::DirtyVsExternal,
                            });
                        }
                    }
                    PersistErrorKind::WriteFailed => {
                        e.in_flight = false;
                        e.needs_enqueue = true;
                        e.retry_at = Some(Instant::now() + WRITE_RETRY_DELAY);
                    }
                    PersistErrorKind::Cancelled => {
                        e.in_flight = false;
                        e.needs_enqueue = true;
                    }
                    PersistErrorKind::OperationFailed => {}
                }
                let changed = self.account(before, e.flags());
                Self::dirty_event(changed, &mut ev);
            }
        }
        self.emit_all(ev);
    }

    /// Re-sends structural commands and dirty entries that hit a full queue.
    pub fn resync_persist_queue(&self) {
        loop {
            let next = self.deferred.lock().pop_front();
            match next {
                None => break,
                Some(cmd) => match self.persist_tx.try_send(cmd) {
                    Ok(()) => continue,
                    Err(mpsc::error::TrySendError::Full(cmd)) => {
                        self.deferred.lock().push_front(cmd);
                        return;
                    }
                    Err(mpsc::error::TrySendError::Closed(_)) => return,
                },
            }
        }
        let now = Instant::now();
        let due: Vec<ProjectPath> = self
            .files
            .iter()
            .filter(|e| {
                e.needs_enqueue
                    && e.state == FileState::Dirty
                    && e.retry_at.is_none_or(|t| t <= now)
            })
            .map(|e| e.key().clone())
            .collect();
        for p in due {
            let _ = self.enqueue_write(&p);
        }
    }

    // ---- counters --------------------------------------------------------------

    /// Current save-queue counters.
    pub fn dirty_summary(&self) -> DirtySummary {
        DirtySummary {
            pending_writes: self.dirty.load(Ordering::SeqCst),
            in_flight: self.in_flight.load(Ordering::SeqCst),
        }
    }

    /// Updates the "changes not yet versioned" counter; emits only on change.
    pub fn set_uncommitted(&self, count: usize) {
        self.set_uncommitted_status(count, false);
    }

    /// Updates the count and emits when either the count or the changed paths changed.
    pub fn set_uncommitted_status(&self, count: usize, status_changed: bool) {
        if self.uncommitted.swap(count, Ordering::SeqCst) != count || status_changed {
            self.emit(DomainEvent::UncommittedChanged { count });
        }
    }

    /// Absolute project root.
    pub fn root(&self) -> &Path {
        &self.root
    }
}

impl ProjectState {
    /// Forgets recorded size/mtime so the next `reconcile` re-hashes every
    /// loaded file (used after bulk disk changes such as restore or pull).
    pub fn invalidate_disk_stamps(&self) {
        for mut e in self.files.iter_mut() {
            e.modified = SystemTime::UNIX_EPOCH;
        }
    }
}
