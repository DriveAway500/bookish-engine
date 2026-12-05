use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::SystemTime;

use super::conflict::{decide, Decision, DiskState, FileState};
use super::events::{DomainEvent, ExternalKind};
use super::state::{
    is_loadable_path, load_populated, FileEntry, ProjectState, ReconcileReport, Resolution,
};
use crate::modules::error::{ConflictKind, MosaicError, MosaicResult};
use crate::modules::fs::{self, Blake3Hash, FsEvent, Probe, ScanOptions, TEMP_PREFIX};
use crate::modules::paths::{layout, DirEntry, EntryKind, ProjectPath};

/// What the disk looks like for one path (hash computed already).
enum Disk {
    Missing,
    Present {
        hash: Blake3Hash,
        size: u64,
        modified: SystemTime,
    },
}

impl Disk {
    fn state(&self) -> DiskState {
        match self {
            Disk::Missing => DiskState::Missing,
            Disk::Present { hash, .. } => DiskState::Hash(*hash),
        }
    }
}

#[derive(PartialEq, Eq)]
enum Applied {
    NoChange,
    Changed,
    Conflict,
}

impl ProjectState {
    fn relative(&self, abs: &Path) -> Option<ProjectPath> {
        let canon = fs::canonicalize(&self.root).ok();
        let rel = abs
            .strip_prefix(&self.root)
            .ok()
            .or_else(|| canon.as_deref().and_then(|c| abs.strip_prefix(c).ok()))?;
        if rel
            .components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with(TEMP_PREFIX))
        {
            return None;
        }
        ProjectPath::new(rel).ok() // rejects `.git`, `..`, invalid names
    }

    /// Applies a debounced filesystem event. Directory and rename events are
    /// routed to [`ProjectState::reconcile`]; `Bulk` is a no-op (the project
    /// module reconciles on its own schedule).
    pub fn on_fs_event(&self, event: FsEvent) -> MosaicResult<()> {
        match event {
            FsEvent::Bulk => Ok(()),
            FsEvent::Renamed { .. } => self.reconcile().map(|_| ()),
            FsEvent::Created(p) | FsEvent::Modified(p) | FsEvent::Removed(p) => {
                match self.relative(&p) {
                    Some(rel) => self.refresh_path(&rel),
                    None => Ok(()),
                }
            }
        }
    }

    fn refresh_path(&self, rel: &ProjectPath) -> MosaicResult<()> {
        if self.files.get(rel).is_some_and(|e| e.in_flight) {
            return Ok(());
        }
        let abs = rel.resolve(&self.root);
        let mut ev = Vec::new();
        let disk = match fs::probe(&abs)? {
            Probe::Dir => {
                self.reconcile()?;
                return Ok(());
            }
            Probe::File { size, modified } => Disk::Present {
                hash: fs::hash_file(&abs)?,
                size,
                modified,
            },
            Probe::Other => return Ok(()), // symlink or special file
            Probe::Missing => {
                if self.tree_kind(rel) == Some(EntryKind::Dir) {
                    self.reconcile()?;
                    return Ok(());
                }
                Disk::Missing
            }
        };

        if self.files.contains_key(rel) {
            self.apply_disk(rel, &disk, &mut ev);
        } else {
            match disk {
                Disk::Present { size, modified, .. } => {
                    if self.tree_kind(rel) == Some(EntryKind::Dir) {
                        self.reconcile()?;
                        return Ok(());
                    }
                    let known = self.tree_kind(rel).is_some();
                    self.add_from_disk(rel, size, modified, &mut ev);
                    if known {
                        // Unloaded file changed: just refresh the tree node.
                        ev.retain(|e| !matches!(e, DomainEvent::ExternalChange { .. }));
                    }
                }
                Disk::Missing => {
                    if self.tree_kind(rel).is_some() {
                        self.tree_remove_subtree(rel);
                        ev.push(DomainEvent::ExternalChange {
                            path: rel.clone(),
                            kind: ExternalKind::Removed,
                        });
                        ev.push(DomainEvent::TreeChanged);
                    }
                }
            }
        }
        self.emit_all(ev);
        Ok(())
    }

    /// A file exists on disk that the store did not know (or did not load).
    fn add_from_disk(
        &self,
        path: &ProjectPath,
        size: u64,
        modified: SystemTime,
        ev: &mut Vec<DomainEvent>,
    ) {
        let was_known = self.tree_kind(path).is_some();
        self.tree_upsert(DirEntry {
            path: path.clone(),
            kind: EntryKind::File,
            size,
            modified,
        });
        if is_loadable_path(path) {
            match load_populated(&self.root, path) {
                Ok(p) => {
                    let entry = FileEntry::from_populated(p);
                    let content = entry.content.clone();
                    let changed = self.put_entry(path.clone(), entry);
                    Self::dirty_event(changed, ev);
                    self.refresh_canvas(path, &content);
                }
                Err(e) => tracing::debug!("could not load {path}: {e}"),
            }
        }
        ev.push(DomainEvent::ExternalChange {
            path: path.clone(),
            kind: ExternalKind::Created,
        });
        if !was_known {
            ev.push(DomainEvent::TreeChanged);
        }
    }

    fn apply_disk(&self, path: &ProjectPath, disk: &Disk, ev: &mut Vec<DomainEvent>) -> Applied {
        let decision = match self.files.get(path) {
            Some(e) if !e.in_flight => {
                decide(e.state, e.content_hash, e.on_disk_hash, disk.state())
            }
            _ => return Applied::NoChange,
        };
        match decision {
            Decision::NoOp => {
                if let Disk::Present { size, modified, .. } = disk {
                    if let Some(mut e) = self.files.get_mut(path) {
                        e.size = *size;
                        e.modified = *modified;
                    }
                }
                Applied::NoChange
            }
            Decision::AdoptClean => {
                if let (
                    Disk::Present {
                        hash,
                        size,
                        modified,
                    },
                    Some(mut e),
                ) = (disk, self.files.get_mut(path))
                {
                    let before = e.flags();
                    e.on_disk_hash = Some(*hash);
                    e.state = FileState::Clean;
                    e.needs_enqueue = false;
                    e.retry_at = None;
                    e.size = *size;
                    e.modified = *modified;
                    let changed = self.account(before, e.flags());
                    Self::dirty_event(changed, ev);
                }
                Applied::Changed
            }
            Decision::Reload => match load_populated(&self.root, path) {
                Ok(p) => {
                    let (size, modified) = (p.size, p.modified);
                    let fresh = FileEntry::from_populated(p);
                    let content = fresh.content.clone();
                    // Re-check under the lock: an edit may have raced the read.
                    let still_clean = self
                        .files
                        .get(path)
                        .is_some_and(|e| e.state == FileState::Clean && !e.in_flight);
                    if !still_clean {
                        return Applied::NoChange;
                    }
                    let changed = self.put_entry(path.clone(), fresh);
                    Self::dirty_event(changed, ev);
                    self.tree_touch(path, size, modified);
                    self.refresh_canvas(path, &content);
                    ev.push(DomainEvent::ExternalChange {
                        path: path.clone(),
                        kind: ExternalKind::Modified,
                    });
                    Applied::Changed
                }
                Err(e) => {
                    tracing::debug!("reload of {path} failed: {e}");
                    Applied::NoChange
                }
            },
            Decision::ConflictModified => {
                self.mark_conflict(path, ConflictKind::DirtyVsExternal, ev)
            }
            Decision::ConflictDeleted => {
                self.mark_conflict(path, ConflictKind::DeletedExternally, ev)
            }
            Decision::Remove => {
                let changed = self.take_entry(path);
                Self::dirty_event(changed, ev);
                if let Some(folder) = layout::canvas_folder(path) {
                    self.canvases.remove(&folder);
                }
                self.tree_remove_subtree(path);
                ev.push(DomainEvent::ExternalChange {
                    path: path.clone(),
                    kind: ExternalKind::Removed,
                });
                ev.push(DomainEvent::TreeChanged);
                Applied::Changed
            }
        }
    }

    fn mark_conflict(
        &self,
        path: &ProjectPath,
        kind: ConflictKind,
        ev: &mut Vec<DomainEvent>,
    ) -> Applied {
        if let Some(mut e) = self.files.get_mut(path) {
            if e.state == FileState::Dirty {
                e.state = FileState::Conflicted;
                e.needs_enqueue = false;
                ev.push(DomainEvent::Conflict {
                    path: path.clone(),
                    kind,
                });
                return Applied::Conflict;
            }
        }
        Applied::NoChange
    }

    /// Full comparison against the disk. Hashes only files whose size or mtime
    /// differ from what was recorded.
    pub fn reconcile(&self) -> MosaicResult<ReconcileReport> {
        let scan = fs::scan_tree(
            &self.root,
            &ScanOptions {
                respect_gitignore: true,
                max_depth: None,
            },
        )?;
        let by_path: HashMap<&ProjectPath, &DirEntry> = scan.iter().map(|d| (&d.path, d)).collect();
        let mut report = ReconcileReport {
            scanned: 0,
            drift_resolved: 0,
            conflicts: 0,
        };
        let mut ev = Vec::new();

        let keys: Vec<ProjectPath> = self.files.iter().map(|e| e.key().clone()).collect();
        for k in keys {
            let skip = self.files.get(&k).is_none_or(|e| e.in_flight);
            if skip {
                continue;
            }
            report.scanned += 1;
            let disk = match by_path.get(&k) {
                Some(d) if d.kind == EntryKind::File => {
                    let unchanged = self
                        .files
                        .get(&k)
                        .is_some_and(|e| e.size == d.size && e.modified == d.modified);
                    if unchanged {
                        continue;
                    }
                    match fs::hash_file(&k.resolve(&self.root)) {
                        Ok(hash) => Disk::Present {
                            hash,
                            size: d.size,
                            modified: d.modified,
                        },
                        Err(_) => continue,
                    }
                }
                _ => Disk::Missing,
            };
            if self.apply_disk(&k, &disk, &mut ev) == Applied::Changed {
                report.drift_resolved += 1;
            }
        }

        for d in &scan {
            if d.kind == EntryKind::File
                && !self.files.contains_key(&d.path)
                && self.tree_kind(&d.path).is_none()
            {
                self.add_from_disk(&d.path, d.size, d.modified, &mut ev);
                report.drift_resolved += 1;
            }
        }

        // Rebuild the tree from the scan, keeping what exists only in memory.
        let old = self.tree_all();
        let mut new_tree: BTreeMap<ProjectPath, DirEntry> =
            scan.into_iter().map(|d| (d.path.clone(), d)).collect();
        let unsaved: Vec<ProjectPath> = self
            .files
            .iter()
            .filter(|e| e.on_disk_hash.is_none())
            .map(|e| e.key().clone())
            .collect();
        for p in unsaved {
            if let Some(n) = old.iter().find(|d| d.path == p) {
                new_tree.insert(p.clone(), n.clone());
            }
            let mut parent = p.parent_folder();
            while let Some(dir) = parent {
                if dir.is_root() {
                    break;
                }
                if let Some(n) = old.iter().find(|d| d.path == dir) {
                    new_tree.entry(dir.clone()).or_insert_with(|| n.clone());
                }
                parent = dir.parent_folder();
            }
        }
        let shape = |it: &mut dyn Iterator<Item = (&ProjectPath, EntryKind)>| {
            it.map(|(p, k)| (p.clone(), k)).collect::<Vec<_>>()
        };
        let before = shape(&mut old.iter().map(|d| (&d.path, d.kind)));
        let after = shape(&mut new_tree.values().map(|d| (&d.path, d.kind)));
        *self.tree.write() = new_tree;
        if before != after && !ev.iter().any(|e| matches!(e, DomainEvent::TreeChanged)) {
            ev.push(DomainEvent::TreeChanged);
        }
        report.conflicts = self.conflicted_paths().len();
        self.emit_all(ev);
        Ok(report)
    }

    /// Settles a conflict in favor of memory or disk.
    pub fn resolve_conflict(&self, path: &ProjectPath, resolution: Resolution) -> MosaicResult<()> {
        let conflicted = self
            .files
            .get(path)
            .map(|e| e.state == FileState::Conflicted)
            .ok_or_else(|| MosaicError::not_found(path.as_path()))?;
        if !conflicted {
            return Ok(());
        }
        let abs = path.resolve(&self.root);
        let mut ev = Vec::new();
        match resolution {
            Resolution::KeepMine => {
                let disk_hash = if abs.is_file() {
                    Some(fs::hash_file(&abs)?)
                } else {
                    None
                };
                if let Some(mut e) = self.files.get_mut(path) {
                    e.state = FileState::Dirty; // still unsaved: counters unchanged
                    e.on_disk_hash = disk_hash;
                    e.needs_enqueue = false;
                }
                self.enqueue_write(path)?;
            }
            Resolution::TakeTheirs => {
                if abs.is_file() {
                    let p = load_populated(&self.root, path)?;
                    let (size, modified) = (p.size, p.modified);
                    let fresh = FileEntry::from_populated(p);
                    let content = fresh.content.clone();
                    let changed = self.put_entry(path.clone(), fresh);
                    Self::dirty_event(changed, &mut ev);
                    self.tree_touch(path, size, modified);
                    self.refresh_canvas(path, &content);
                    ev.push(DomainEvent::ExternalChange {
                        path: path.clone(),
                        kind: ExternalKind::Modified,
                    });
                } else {
                    let changed = self.take_entry(path);
                    Self::dirty_event(changed, &mut ev);
                    if let Some(folder) = layout::canvas_folder(path) {
                        self.canvases.remove(&folder);
                    }
                    self.tree_remove_subtree(path);
                    ev.push(DomainEvent::ExternalChange {
                        path: path.clone(),
                        kind: ExternalKind::Removed,
                    });
                    ev.push(DomainEvent::TreeChanged);
                }
            }
        }
        self.emit_all(ev);
        Ok(())
    }
}
