use std::sync::Arc;
use std::time::SystemTime;

use tokio::sync::mpsc::error::TrySendError;

use super::conflict::FileState;
use super::events::DomainEvent;
use super::state::{FileEntry, Mode, ProjectState};
use crate::modules::canvas::CanvasMeta;
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::fs::hash_bytes;
use crate::modules::paths::{DirEntry, EntryKind, ProjectPath};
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
        if path.is_canvas_metadata() {
            self.refresh_canvas(path, &arc);
        }
        self.enqueue_write(path)
    }

    /// Creates an empty file. `AlreadyExists` if present, `NotFound` if the parent is missing.
    pub fn create_file(&self, path: &ProjectPath) -> MosaicResult<()> {
        self.create_file_with(path, String::new())
    }

    fn create_file_with(&self, path: &ProjectPath, content: String) -> MosaicResult<()> {
        not_root(path)?;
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

    /// Creates a directory (and queues its creation on disk).
    pub fn create_dir(&self, path: &ProjectPath) -> MosaicResult<()> {
        not_root(path)?;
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

    /// Deletes a file or folder (recursively); the disk side goes to the OS trash.
    pub fn delete(&self, path: &ProjectPath) -> MosaicResult<()> {
        not_root(path)?;
        if !self.contains(path) {
            return Err(MosaicError::not_found(path.as_path()));
        }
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
        self.canvases.retain(|k, _| !k.starts_with(path));
        if let Some(folder) = path.to_canvas_folder() {
            self.canvases.remove(&folder);
        }
        self.tree_remove_subtree(path);
        ev.push(DomainEvent::TreeChanged);
        self.emit_all(ev);
        self.send_structural(PersistCommand::Delete { path: path.clone() })
    }

    /// Renames a file or folder. Renaming a canvas folder also renames its
    /// metadata file (`<old>.json` → `<new>.json`) and re-keys the canvas cache.
    pub fn rename(&self, from: &ProjectPath, to: &ProjectPath) -> MosaicResult<()> {
        not_root(from)?;
        not_root(to)?;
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

        // Canvas folder renamed to a different name: metadata file follows.
        let meta_rename = if is_dir && from.file_name() != to.file_name() {
            match ProjectPath::canvas_metadata_for(from) {
                Some(old_meta) if self.contains(&old_meta) => {
                    let new_meta = ProjectPath::canvas_metadata_for(to);
                    if let Some(new_meta) = &new_meta {
                        // The new name must be free *inside the folder being moved*.
                        let clash = remap(new_meta, to, from);
                        if self.contains(&clash) {
                            return Err(MosaicError::AlreadyExists {
                                path: new_meta.as_path().to_path_buf(),
                            });
                        }
                    }
                    new_meta.map(|n| (remap(&old_meta, from, to), n))
                }
                _ => None,
            }
        } else {
            None
        };

        // 1. memory: files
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
        // 2. memory: tree
        {
            let mut t = self.tree.write();
            let keys: Vec<ProjectPath> =
                t.keys().filter(|k| k.starts_with(from)).cloned().collect();
            for k in keys {
                if let Some(mut d) = t.remove(&k) {
                    let new = remap(&k, from, to);
                    d.path = new.clone();
                    t.insert(new, d);
                }
            }
        }
        // 3. memory: canvas cache (root-relative paths must follow the move)
        let canv: Vec<ProjectPath> = self
            .canvases
            .iter()
            .filter(|e| e.key().starts_with(from))
            .map(|e| e.key().clone())
            .collect();
        for k in canv {
            if let Some((_, meta)) = self.canvases.remove(&k) {
                let m = remap_meta(&meta, from, to);
                self.canvases.insert(m.folder.clone(), m);
            }
        }
        // 4. metadata file follows the folder name
        if let Some((old_meta, new_meta)) = &meta_rename {
            if let Some((_, entry)) = self.files.remove(old_meta) {
                self.files.insert(new_meta.clone(), entry);
                new_keys.retain(|k| k != old_meta);
                new_keys.push(new_meta.clone());
            }
            let mut t = self.tree.write();
            if let Some(mut d) = t.remove(old_meta) {
                d.path = new_meta.clone();
                t.insert(new_meta.clone(), d);
            }
        }
        self.emit(DomainEvent::TreeChanged);

        // 5. persistence, in order
        self.send_structural(PersistCommand::Rename {
            from: from.clone(),
            to: to.clone(),
        })?;
        if let Some((old_meta, new_meta)) = meta_rename {
            self.send_structural(PersistCommand::Rename {
                from: old_meta,
                to: new_meta,
            })?;
        }
        // 6. writes queued under the old names were flushed before the rename by
        //    the worker; re-queue dirty entries so they settle under the new names.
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
    pub fn save_canvas(&self, folder: &ProjectPath, mut meta: CanvasMeta) -> MosaicResult<()> {
        not_root(folder)?;
        if self.tree_kind(folder) != Some(EntryKind::Dir) {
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
        let bytes = meta.to_json()?;
        let text = String::from_utf8(bytes)
            .map_err(|_| MosaicError::internal("canvas JSON is not UTF-8"))?;
        let meta_path =
            ProjectPath::canvas_metadata_for(folder).ok_or_else(|| MosaicError::InvalidPath {
                reason: "the root is not a canvas".into(),
            })?;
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
        not_root(folder)?;
        let meta_path =
            ProjectPath::canvas_metadata_for(folder).ok_or_else(|| MosaicError::InvalidPath {
                reason: "the root is not a canvas".into(),
            })?;
        if self.contains(&meta_path) {
            return Err(MosaicError::AlreadyExists {
                path: meta_path.as_path().to_path_buf(),
            });
        }
        if !self.contains(folder) {
            self.create_dir(folder)?;
        } else if self.tree_kind(folder) != Some(EntryKind::Dir) {
            return Err(MosaicError::InvalidPath {
                reason: "canvas target is not a folder".into(),
            });
        }
        let meta = CanvasMeta::new(folder.clone());
        self.save_canvas(folder, meta.clone())?;
        Ok(meta)
    }
}
