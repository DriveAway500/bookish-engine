use std::sync::Arc;
use std::time::SystemTime;

use tokio::sync::mpsc::error::TrySendError;

use super::conflict::FileState;
use super::events::DomainEvent;
use super::state::{FileEntry, Mode, ProjectState};
use crate::modules::canvas::CanvasMeta;
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::fs::hash_bytes;
use crate::modules::paths::{layout, DirEntry, EntryKind, ProjectPath};
use crate::modules::persist::PersistCommand;

fn remap(p: &ProjectPath, from: &ProjectPath, to: &ProjectPath) -> ProjectPath {
    match p.strip_prefix(from) {
        Some(rest) => to.join(&rest),
        None => p.clone(),
    }
}

fn remap_meta(meta: &CanvasMeta, from: &ProjectPath, to: &ProjectPath) -> CanvasMeta {
    let mut m = meta.clone();
    m.folder = remap(&meta.folder, from, to);
    m.pieces = meta
        .pieces
        .iter()
        .map(|(k, v)| (remap(k, from, to), *v))
        .collect();
    for c in &mut m.connections {
        c.from = remap(&c.from, from, to);
        c.to = remap(&c.to, from, to);
    }
    m
}

fn not_root(path: &ProjectPath) -> MosaicResult<()> {
    if path.is_root() {
        Err(MosaicError::InvalidPath {
            reason: "the project root cannot be targeted by this operation".into(),
        })
    } else {
        Ok(())
    }
}

/// The app's own folder is managed by the app: authors cannot create, move or
/// delete anything inside it through the file operations.
fn not_app_path(path: &ProjectPath) -> MosaicResult<()> {
    if layout::is_app_path(path) {
        Err(MosaicError::InvalidPath {
            reason: format!("`{}` is managed by the app", layout::APP_DIR),
        })
    } else {
        Ok(())
    }
}

impl ProjectState {
    // ---- queue plumbing --------------------------------------------------------

    /// Queues the current content of `path` for writing (no-op unless Dirty).
    pub(super) fn enqueue_write(&self, path: &ProjectPath) -> MosaicResult<()> {
        let blocked = !self.deferred.lock().is_empty();
        let cmd = {
            let mut e = match self.files.get_mut(path) {
                Some(e) => e,
                None => return Ok(()),
            };
            if e.state != FileState::Dirty || matches!(e.mode, Mode::ReadOnly(_)) {
                return Ok(());
            }
            let before = e.flags();
            if blocked {
                // Order matters: structural commands are still waiting.
                e.needs_enqueue = true;
                return Ok(());
            }
            e.in_flight = true;
            e.needs_enqueue = false;
            e.retry_at = None;
            let _ = self.account(before, e.flags());
            PersistCommand::Write {
                path: path.clone(),
                snapshot: e.content.clone(),
                content_hash: e.content_hash,
                expected_disk_hash: e.on_disk_hash,
            }
        };
        match self.persist_tx.try_send(cmd) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => {
                self.mark_not_sent(path, true);
                Ok(())
            }
            Err(TrySendError::Closed(_)) => {
                self.mark_not_sent(path, false);
                Err(MosaicError::internal("persistence worker is not running"))
            }
        }
    }

    fn mark_not_sent(&self, path: &ProjectPath, retry: bool) {
        if let Some(mut e) = self.files.get_mut(path) {
            let before = e.flags();
            e.in_flight = false;
            e.needs_enqueue = retry;
            let _ = self.account(before, e.flags());
        }
    }

    /// Sends a rename/delete/create-dir command, preserving order if the queue
    /// is full (the command waits in `deferred` until `resync_persist_queue`).
    pub(super) fn send_structural(&self, cmd: PersistCommand) -> MosaicResult<()> {
        let blocked = !self.deferred.lock().is_empty();
        if blocked {
            self.deferred.lock().push_back(cmd);
            return Ok(());
        }
        match self.persist_tx.try_send(cmd) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(cmd)) => {
                self.deferred.lock().push_back(cmd);
                Ok(())
            }
            Err(TrySendError::Closed(_)) => {
                Err(MosaicError::internal("persistence worker is not running"))
            }
        }
    }

    // ---- file operations ---------------------------------------------------------

    /// Replaces the content of a loaded file and queues it for saving.
    pub fn write_file(&self, path: &ProjectPath, content: String) -> MosaicResult<()> {
        not_root(path)?;
        let hash = hash_bytes(content.as_bytes());
        let size = content.len() as u64;
        let now = SystemTime::now();
        let arc = Arc::new(content);
        let mut ev = Vec::new();
        {
            let mut e = match self.files.get_mut(path) {
                Some(e) => e,
                None => {
                    return Err(if self.tree_kind(path) == Some(EntryKind::File) {
                        MosaicError::Unsupported {
                            reason: format!("{path} is not an editable document"),
                        }
                    } else {
                        MosaicError::not_found(path.as_path())
                    })
                }
            };
            if let Mode::ReadOnly(reason) = &e.mode {
                return Err(MosaicError::Unsupported {
                    reason: format!("{path} is read-only: {reason}"),
                });
            }
            if e.content_hash == hash {
                return Ok(());
            }
            let before = e.flags();
            e.content = arc.clone();
            e.content_hash = hash;
            e.size = size;
            e.modified = now;
            if e.state == FileState::Clean {
                e.state = FileState::Dirty;
            }
            let changed = self.account(before, e.flags());
            Self::dirty_event(changed, &mut ev);
        }
        self.emit_all(ev);
        self.tree_touch(path, size, now);
        self.refresh_canvas(path, &arc);
        self.enqueue_write(path)
    }

    /// Creates an empty file. `AlreadyExists` if present, `NotFound` if the parent is missing.
    pub fn create_file(&self, path: &ProjectPath) -> MosaicResult<()> {
        self.create_file_with(path, String::new())
    }

    /// Creates a document with exactly `content` (BOM, line endings and all).
    /// Used by Markdown import. Same errors as [`ProjectState::create_file`].
    pub fn create_file_with_content(
        &self,
        path: &ProjectPath,
        content: String,
    ) -> MosaicResult<()> {
        not_app_path(path)?;
        self.create_file_with(path, content)
    }

    /// Registers a new binary file (an imported image) and queues it for
    /// writing. The file never overwrites anything: `AlreadyExists` if the path
    /// is taken, `NotFound` if the parent folder is missing. Binary files are
    /// not loaded into memory; they live in the tree and on disk only.
    pub fn add_binary_file(&self, path: &ProjectPath, bytes: Vec<u8>) -> MosaicResult<()> {
        not_root(path)?;
        not_app_path(path)?;
        if self.contains(path) {
            return Err(MosaicError::AlreadyExists {
                path: path.as_path().to_path_buf(),
            });
        }
        if !self.parent_exists(path) {
            return Err(MosaicError::not_found(
                path.parent_folder()
                    .unwrap_or_else(ProjectPath::root)
                    .as_path(),
            ));
        }
        self.tree_upsert(DirEntry {
            path: path.clone(),
            kind: EntryKind::File,
            size: bytes.len() as u64,
            modified: SystemTime::now(),
        });
        self.emit(DomainEvent::TreeChanged);
        self.send_structural(PersistCommand::WriteNew {
            path: path.clone(),
            bytes: Arc::new(bytes),
        })
    }

    fn create_file_with(&self, path: &ProjectPath, content: String) -> MosaicResult<()> {
        not_root(path)?;
        if self.contains(path) {
            return Err(MosaicError::AlreadyExists {
                path: path.as_path().to_path_buf(),
            });
        }
        if layout::is_app_path(path) {
            self.ensure_app_dirs(path);
        } else if !self.parent_exists(path) {
            return Err(MosaicError::not_found(
                path.parent_folder()
                    .unwrap_or_else(ProjectPath::root)
                    .as_path(),
            ));
        }
        let now = SystemTime::now();
        let size = content.len() as u64;
        let entry = FileEntry {
            content_hash: hash_bytes(content.as_bytes()),
            content: Arc::new(content),
            on_disk_hash: None,
            size,
            modified: now,
            state: FileState::Dirty,
            in_flight: false,
            needs_enqueue: false,
            retry_at: None,
            mode: Mode::Editable,
        };
        let mut ev = Vec::new();
        let changed = self.put_entry(path.clone(), entry);
        Self::dirty_event(changed, &mut ev);
        self.tree_upsert(DirEntry {
            path: path.clone(),
            kind: EntryKind::File,
            size,
            modified: now,
        });
        ev.push(DomainEvent::TreeChanged);
        self.emit_all(ev);
        self.enqueue_write(path)
    }

    /// Records the folders above an app file in memory; the persistence worker
    /// creates them on disk together with the file.
    fn ensure_app_dirs(&self, path: &ProjectPath) {
        let mut parent = path.parent_folder();
        while let Some(dir) = parent {
            if dir.is_root() {
                break;
            }
            if self.tree_kind(&dir).is_none() {
                self.tree_upsert(DirEntry {
                    path: dir.clone(),
                    kind: EntryKind::Dir,
                    size: 0,
                    modified: SystemTime::now(),
                });
            }
            parent = dir.parent_folder();
        }
    }

    /// Creates a directory (and queues its creation on disk).
    pub fn create_dir(&self, path: &ProjectPath) -> MosaicResult<()> {
        not_root(path)?;
        not_app_path(path)?;
        if self.contains(path) {
            return Err(MosaicError::AlreadyExists {
                path: path.as_path().to_path_buf(),
            });
        }
        if !self.parent_exists(path) {
            return Err(MosaicError::not_found(
                path.parent_folder()
                    .unwrap_or_else(ProjectPath::root)
                    .as_path(),
            ));
        }
        self.tree_upsert(DirEntry {
            path: path.clone(),
            kind: EntryKind::Dir,
            size: 0,
            modified: SystemTime::now(),
        });
        self.emit(DomainEvent::TreeChanged);
        self.send_structural(PersistCommand::CreateDir { path: path.clone() })
    }

    /// Forgets everything stored under `path` (memory only).
    fn forget_subtree(&self, path: &ProjectPath) {
        let doomed: Vec<ProjectPath> = self
            .files
            .iter()
            .filter(|e| e.key().starts_with(path))
            .map(|e| e.key().clone())
            .collect();
        let mut ev = Vec::new();
        for p in doomed {
            let changed = self.take_entry(&p);
            Self::dirty_event(changed, &mut ev);
        }
        self.tree_remove_subtree(path);
        self.emit_all(ev);
    }

    /// Drops the canvases of `folder` and of every folder below it.
    fn delete_canvas_data(&self, folder: &ProjectPath) -> MosaicResult<()> {
        self.canvases.retain(|k, _| !k.starts_with(folder));
        let mirror = match layout::canvas_dir(folder) {
            Ok(m) => m,
            Err(_) => return Ok(()), // hidden folders have none
        };
        if !self.contains(&mirror) {
            return Ok(());
        }
        self.forget_subtree(&mirror);
        self.send_structural(PersistCommand::Delete { path: mirror })
    }

    /// Deletes a file or folder (recursively); the disk side goes to the OS
    /// trash. Canvases of the deleted folders go with them.
    pub fn delete(&self, path: &ProjectPath) -> MosaicResult<()> {
        not_root(path)?;
        not_app_path(path)?;
        if !self.contains(path) {
            return Err(MosaicError::not_found(path.as_path()));
        }
        let is_dir = self.tree_kind(path) == Some(EntryKind::Dir);
        self.forget_subtree(path);
        self.emit(DomainEvent::TreeChanged);
        self.send_structural(PersistCommand::Delete { path: path.clone() })?;
        if is_dir {
            self.delete_canvas_data(path)?;
        }
        Ok(())
    }

    /// Moves every entry under `from` to `to` in memory; returns the new file keys.
    fn move_subtree(&self, from: &ProjectPath, to: &ProjectPath) -> Vec<ProjectPath> {
        let moved: Vec<ProjectPath> = self
            .files
            .iter()
            .filter(|e| e.key().starts_with(from))
            .map(|e| e.key().clone())
            .collect();
        let mut new_keys = Vec::with_capacity(moved.len());
        for old in &moved {
            if let Some((_, entry)) = self.files.remove(old) {
                let new = remap(old, from, to);
                self.files.insert(new.clone(), entry);
                new_keys.push(new);
            }
        }
        let mut t = self.tree.write();
        let keys: Vec<ProjectPath> = t.keys().filter(|k| k.starts_with(from)).cloned().collect();
        for k in keys {
            if let Some(mut d) = t.remove(&k) {
                let new = remap(&k, from, to);
                d.path = new.clone();
                t.insert(new, d);
            }
        }
        new_keys
    }

    /// Renames a file or folder. The canvases of a renamed folder (and of its
    /// sub-folders) follow, because their mirror folder is renamed with it.
    pub fn rename(&self, from: &ProjectPath, to: &ProjectPath) -> MosaicResult<()> {
        not_root(from)?;
        not_root(to)?;
        not_app_path(from)?;
        not_app_path(to)?;
        if !self.contains(from) {
            return Err(MosaicError::not_found(from.as_path()));
        }
        if self.contains(to) {
            return Err(MosaicError::AlreadyExists {
                path: to.as_path().to_path_buf(),
            });
        }
        if to.starts_with(from) {
            return Err(MosaicError::InvalidPath {
                reason: "cannot move a folder into itself".into(),
            });
        }
        if !self.parent_exists(to) {
            return Err(MosaicError::not_found(
                to.parent_folder()
                    .unwrap_or_else(ProjectPath::root)
                    .as_path(),
            ));
        }
        let is_dir = self.tree_kind(from) == Some(EntryKind::Dir);

        // Canvas data of a moved folder: stale data left at the destination is
        // dropped first, and data cannot follow a folder that becomes hidden.
        let mut canvas_move = None;
        if is_dir {
            if let Ok(old_mirror) = layout::canvas_dir(from) {
                match layout::canvas_dir(to) {
                    Ok(new_mirror) => {
                        self.delete_canvas_data(to)?;
                        if self.contains(&old_mirror) {
                            canvas_move = Some((old_mirror, new_mirror));
                        }
                    }
                    Err(_) => self.delete_canvas_data(from)?,
                }
            }
        }

        let mut new_keys = self.move_subtree(from, to);
        if let Some((old_mirror, new_mirror)) = &canvas_move {
            new_keys.extend(self.move_subtree(old_mirror, new_mirror));
        }
        let cached: Vec<ProjectPath> = self
            .canvases
            .iter()
            .filter(|e| e.key().starts_with(from))
            .map(|e| e.key().clone())
            .collect();
        for k in cached {
            if let Some((_, meta)) = self.canvases.remove(&k) {
                let m = remap_meta(&meta, from, to);
                self.canvases.insert(m.folder.clone(), m);
            }
        }
        self.emit(DomainEvent::TreeChanged);

        self.send_structural(PersistCommand::Rename {
            from: from.clone(),
            to: to.clone(),
        })?;
        if let Some((old_mirror, new_mirror)) = canvas_move {
            self.send_structural(PersistCommand::Rename {
                from: old_mirror,
                to: new_mirror,
            })?;
        }
        // Writes queued under the old names were flushed before the rename by
        // the worker; re-queue dirty entries so they settle under the new names.
        for k in new_keys {
            if let Some(mut e) = self.files.get_mut(&k) {
                let before = e.flags();
                e.in_flight = false;
                let _ = self.account(before, e.flags());
            }
            self.enqueue_write(&k)?;
        }
        Ok(())
    }

    // ---- canvases ----------------------------------------------------------------

    /// Validates, serializes and queues canvas metadata. Never touches Git.
    /// The project root (`folder` empty) has a canvas like any other folder.
    pub fn save_canvas(&self, folder: &ProjectPath, mut meta: CanvasMeta) -> MosaicResult<()> {
        let meta_path = layout::canvas_file(folder)?;
        if !self.is_dir(folder) {
            return Err(MosaicError::not_found(folder.as_path()));
        }
        meta.folder = folder.clone();
        meta.validate()?;
        let missing = meta.dangling(&|p| self.contains(p));
        if !missing.is_empty() {
            let names: Vec<String> = missing.iter().map(|p| p.to_string()).collect();
            return Err(MosaicError::InvalidMetadata {
                folder: folder.as_path().to_path_buf(),
                reason: format!("pieces do not exist: {}", names.join(", ")),
            });
        }
        let text = String::from_utf8(meta.to_json()?)
            .map_err(|_| MosaicError::internal("canvas JSON is not UTF-8"))?;
        meta.schema_version = crate::modules::canvas::CURRENT_SCHEMA_VERSION;
        self.canvases.insert(folder.clone(), meta);

        if self.files.contains_key(&meta_path) {
            self.write_file(&meta_path, text)
        } else if self.tree_kind(&meta_path).is_some() {
            Err(MosaicError::Unsupported {
                reason: format!("{meta_path} exists but is not loaded"),
            })
        } else {
            self.create_file_with(&meta_path, text)
        }
    }

    /// Author-initiated: creates the folder if needed and an empty canvas.
    pub fn create_canvas(&self, folder: &ProjectPath) -> MosaicResult<CanvasMeta> {
        let meta_path = layout::canvas_file(folder)?;
        if self.contains(&meta_path) {
            return Err(MosaicError::AlreadyExists {
                path: meta_path.as_path().to_path_buf(),
            });
        }
        if !self.contains(folder) {
            self.create_dir(folder)?;
        } else if !self.is_dir(folder) {
            return Err(MosaicError::InvalidPath {
                reason: "canvas target is not a folder".into(),
            });
        }
        let meta = CanvasMeta::new(folder.clone());
        self.save_canvas(folder, meta.clone())?;
        Ok(meta)
    }
}
