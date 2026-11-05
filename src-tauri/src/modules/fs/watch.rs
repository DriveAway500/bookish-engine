use std::path::{Path, PathBuf};
use std::time::Duration;

use notify::event::{ModifyKind, RenameMode};
use notify::{EventKind, RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{new_debouncer, DebounceEventResult, Debouncer, RecommendedCache};
use tokio::sync::mpsc;

use super::atomic::TEMP_PREFIX;
use crate::modules::error::{MosaicError, MosaicResult};

const DEBOUNCE: Duration = Duration::from_millis(400);
const BULK_THRESHOLD: usize = 64;

/// Debounced filesystem change, with absolute paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FsEvent {
    /// Content changed.
    Modified(PathBuf),
    /// New entry.
    Created(PathBuf),
    /// Entry removed.
    Removed(PathBuf),
    /// Entry renamed.
    Renamed {
        /// Old path.
        from: PathBuf,
        /// New path.
        to: PathBuf,
    },
    /// Too many changes (or a watcher error): caller should reconcile.
    Bulk,
}

/// Keeps the OS watcher alive; dropping (or [`WatcherHandle::stop`]) stops it.
pub struct WatcherHandle {
    _debouncer: Debouncer<RecommendedWatcher, RecommendedCache>,
}

fn ignored(roots: &[PathBuf], path: &Path) -> bool {
    let rel = roots.iter().find_map(|r| path.strip_prefix(r).ok());
    let rel = match rel {
        Some(r) => r,
        None => return true, // outside the project
    };
    rel.components().any(|c| {
        let n = c.as_os_str().to_string_lossy();
        n == ".git" || n.starts_with(TEMP_PREFIX)
    })
}

fn translate(roots: &[PathBuf], kind: &EventKind, paths: &[PathBuf]) -> Vec<FsEvent> {
    let keep: Vec<&PathBuf> = paths.iter().filter(|p| !ignored(roots, p)).collect();
    match kind {
        EventKind::Create(_) => keep
            .into_iter()
            .map(|p| FsEvent::Created(p.clone()))
            .collect(),
        EventKind::Remove(_) => keep
            .into_iter()
            .map(|p| FsEvent::Removed(p.clone()))
            .collect(),
        EventKind::Modify(ModifyKind::Name(RenameMode::Both)) if paths.len() == 2 => {
            match (paths.first(), paths.get(1)) {
                (Some(from), Some(to)) => {
                    let (fi, ti) = (ignored(roots, from), ignored(roots, to));
                    match (fi, ti) {
                        (false, false) => vec![FsEvent::Renamed {
                            from: from.clone(),
                            to: to.clone(),
                        }],
                        (false, true) => vec![FsEvent::Removed(from.clone())],
                        (true, false) => vec![FsEvent::Created(to.clone())],
                        (true, true) => vec![],
                    }
                }
                _ => vec![],
            }
        }
        EventKind::Modify(ModifyKind::Name(RenameMode::From)) => keep
            .into_iter()
            .map(|p| FsEvent::Removed(p.clone()))
            .collect(),
        EventKind::Modify(ModifyKind::Name(RenameMode::To)) => keep
            .into_iter()
            .map(|p| FsEvent::Created(p.clone()))
            .collect(),
        EventKind::Modify(_) | EventKind::Any | EventKind::Other => keep
            .into_iter()
            .map(|p| FsEvent::Modified(p.clone()))
            .collect(),
        EventKind::Access(_) => vec![],
    }
}

impl WatcherHandle {
    /// Starts watching `root` recursively. Events are forwarded with `try_send`
    /// (the notify callback runs on a foreign thread and must never block).
    pub fn start(root: &Path, tx: mpsc::Sender<FsEvent>) -> MosaicResult<Self> {
        let mut roots = vec![root.to_path_buf()];
        if let Ok(c) = std::fs::canonicalize(root) {
            if c != root {
                roots.push(c);
            }
        }
        let handler = move |result: DebounceEventResult| {
            let events = match result {
                Ok(batch) => {
                    let mut out = Vec::new();
                    for ev in batch {
                        out.extend(translate(&roots, &ev.event.kind, &ev.event.paths));
                    }
                    out
                }
                Err(errors) => {
                    tracing::warn!("watcher error: {errors:?}");
                    vec![FsEvent::Bulk]
                }
            };
            if events.len() > BULK_THRESHOLD {
                let _ = tx.try_send(FsEvent::Bulk);
                return;
            }
            for ev in events {
                if tx.try_send(ev).is_err() {
                    // Channel full or closed: fall back to a reconcile request.
                    let _ = tx.try_send(FsEvent::Bulk);
                    break;
                }
            }
        };
        let mut debouncer =
            new_debouncer(DEBOUNCE, None, handler).map_err(|e| MosaicError::Io {
                path: Some(root.to_path_buf()),
                message: format!("could not start watcher: {e}"),
                kind: std::io::ErrorKind::Other,
            })?;
        debouncer
            .watch(root, RecursiveMode::Recursive)
            .map_err(|e| MosaicError::Io {
                path: Some(root.to_path_buf()),
                message: format!("could not watch project: {e}"),
                kind: std::io::ErrorKind::Other,
            })?;
        Ok(Self {
            _debouncer: debouncer,
        })
    }

    /// Stops the watcher.
    pub fn stop(self) {
        drop(self);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    async fn wait_for(
        rx: &mut mpsc::Receiver<FsEvent>,
        secs: u64,
        pred: impl Fn(&FsEvent) -> bool,
    ) -> bool {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(secs);
        loop {
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            match tokio::time::timeout(left, rx.recv()).await {
                Ok(Some(ev)) if pred(&ev) => return true,
                Ok(Some(_)) => continue,
                _ => return false,
            }
        }
    }

    #[tokio::test]
    async fn reports_modified_within_two_seconds_and_ignores_git_and_temp() {
        let d = tempfile::tempdir().expect("tmp");
        fs::create_dir_all(d.path().join(".git")).expect("mk");
        let f = d.path().join("a.md");
        fs::write(&f, "1").expect("w");
        let (tx, mut rx) = mpsc::channel(1024);
        let _h = WatcherHandle::start(d.path(), tx).expect("start");
        tokio::time::sleep(Duration::from_millis(300)).await;
        fs::write(d.path().join(".git/HEAD"), "x").expect("w");
        fs::write(d.path().join(format!("{TEMP_PREFIX}zzz")), "x").expect("w");
        fs::write(&f, "2").expect("w");
        let ok = wait_for(
            &mut rx,
            3,
            |e| matches!(e, FsEvent::Modified(p) | FsEvent::Created(p) if p.ends_with("a.md")),
        )
        .await;
        assert!(ok);
        while let Ok(ev) = rx.try_recv() {
            let s = format!("{ev:?}");
            assert!(!s.contains(".git") && !s.contains(TEMP_PREFIX), "{s}");
        }
    }

    #[tokio::test]
    async fn burst_becomes_bulk() {
        let d = tempfile::tempdir().expect("tmp");
        let (tx, mut rx) = mpsc::channel(1024);
        let _h = WatcherHandle::start(d.path(), tx).expect("start");
        tokio::time::sleep(Duration::from_millis(300)).await;
        for i in 0..100 {
            fs::write(d.path().join(format!("f{i}.md")), "x").expect("w");
        }
        assert!(wait_for(&mut rx, 4, |e| *e == FsEvent::Bulk).await);
    }

    #[test]
    fn translate_filters_outside_and_internal() {
        let roots = vec![PathBuf::from("/p")];
        let create = EventKind::Create(notify::event::CreateKind::File);
        assert!(translate(&roots, &create, &[PathBuf::from("/other/a")]).is_empty());
        assert!(translate(&roots, &create, &[PathBuf::from("/p/.git/x")]).is_empty());
        let ev = translate(&roots, &create, &[PathBuf::from("/p/a.md")]);
        assert_eq!(ev, vec![FsEvent::Created(PathBuf::from("/p/a.md"))]);
    }
}
