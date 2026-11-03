use super::tree::is_atomic_temp_path;
use crate::modules::error::{MosaicError, MosaicResult};
use notify::event::{ModifyKind, RenameMode};
use notify::{Event, EventKind, RecursiveMode};
use std::path::{Path, PathBuf};
use std::sync::mpsc as std_mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tokio::sync::mpsc;

#[derive(Clone, Debug)]
pub enum FsEvent {
    Modified(PathBuf),
    Created(PathBuf),
    Removed(PathBuf),
    Renamed { from: PathBuf, to: PathBuf },
    Bulk,
}

pub struct WatcherHandle {
    stop_tx: Option<std_mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl WatcherHandle {
    pub fn start(root: &Path, tx: mpsc::Sender<FsEvent>) -> MosaicResult<Self> {
        let (event_tx, event_rx) = std_mpsc::channel();
        let (stop_tx, stop_rx) = std_mpsc::channel();
        let mut debouncer = notify_debouncer_full::new_debouncer(
            Duration::from_millis(400),
            None,
            event_tx,
        )
        .map_err(|error| MosaicError::io_from(Some(root.to_path_buf()), std::io::Error::other(error.to_string())))?;

        debouncer
            .watch(root, RecursiveMode::Recursive)
            .map_err(|error| MosaicError::io_from(Some(root.to_path_buf()), std::io::Error::other(error.to_string())))?;

        let root = root.to_path_buf();
        let thread = thread::Builder::new()
            .name("mosaicplus-fs-watcher".into())
            .spawn(move || {
                // Keeping the debouncer in this thread keeps the underlying watcher alive.
                let _debouncer = debouncer;
                loop {
                    if stop_rx.try_recv().is_ok() {
                        break;
                    }
                    match event_rx.recv_timeout(Duration::from_millis(80)) {
                        Ok(Ok(events)) => {
                            let translated: Vec<_> = events
                                .iter()
                                .filter_map(|event| translate_event(&event.event, &root))
                                .collect();
                            let outbound = if translated.len() > 1 {
                                Some(FsEvent::Bulk)
                            } else {
                                translated.into_iter().next()
                            };
                            if let Some(event) = outbound {
                                if tx.blocking_send(event).is_err() {
                                    break;
                                }
                            }
                        }
                        Ok(Err(_)) => {
                            if tx.blocking_send(FsEvent::Bulk).is_err() {
                                break;
                            }
                        }
                        Err(std_mpsc::RecvTimeoutError::Timeout) => {}
                        Err(std_mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .map_err(|error| MosaicError::io_from(None, error))?;

        Ok(Self { stop_tx: Some(stop_tx), thread: Some(thread) })
    }

    pub fn stop(mut self) {
        self.stop_inner();
    }

    fn stop_inner(&mut self) {
        if let Some(sender) = self.stop_tx.take() {
            let _ = sender.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for WatcherHandle {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

fn translate_event(event: &Event, root: &Path) -> Option<FsEvent> {
    let paths: Vec<PathBuf> = event
        .paths
        .iter()
        .filter(|path| path.starts_with(root) && !is_filtered(path, root))
        .cloned()
        .collect();
    match (&event.kind, paths.as_slice()) {
        (EventKind::Create(_), [path, ..]) => Some(FsEvent::Created(path.clone())),
        (EventKind::Remove(_), [path, ..]) => Some(FsEvent::Removed(path.clone())),
        (EventKind::Modify(ModifyKind::Name(RenameMode::Both)), [from, to, ..]) => {
            Some(FsEvent::Renamed { from: from.clone(), to: to.clone() })
        }
        (EventKind::Modify(_), [path, ..]) => Some(FsEvent::Modified(path.clone())),
        _ => None,
    }
}

fn is_filtered(path: &Path, root: &Path) -> bool {
    path.strip_prefix(root)
        .map(|relative| relative.components().any(|part| part.as_os_str() == ".git"))
        .unwrap_or(true)
        || is_atomic_temp_path(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[tokio::test]
    async fn forwards_file_changes() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, mut rx) = mpsc::channel(16);
        let watcher = WatcherHandle::start(dir.path(), tx).unwrap();
        let file = dir.path().join("watch.md");
        std::fs::write(&file, "one").unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut received = false;
        while Instant::now() < deadline {
            if let Ok(Some(event)) = tokio::time::timeout(Duration::from_millis(150), rx.recv()).await {
                if matches!(event, FsEvent::Created(_) | FsEvent::Modified(_)) {
                    received = true;
                    break;
                }
            }
        }
        assert!(received);
        watcher.stop();
    }
}
