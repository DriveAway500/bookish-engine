use super::command::{PersistCommand, PersistError, PersistErrorKind, PersistOptions};
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::fs::{hash_bytes, hash_file, write_atomic};
use crate::modules::paths::ProjectPath;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

pub trait PersistCallback: Send + Sync + 'static {
    fn on_saved(&self, path: ProjectPath, hash: crate::modules::fs::Blake3Hash);
    fn on_error(&self, error: PersistError);
}

enum WorkerControl {
    Flush(oneshot::Sender<MosaicResult<()>>),
    Shutdown(oneshot::Sender<MosaicResult<()>>),
}

pub struct PersistWorker {
    control_tx: mpsc::Sender<WorkerControl>,
    task: JoinHandle<()>,
}

impl PersistWorker {
    pub fn spawn(
        root: PathBuf,
        rx: mpsc::Receiver<PersistCommand>,
        callback: Arc<dyn PersistCallback>,
        opts: PersistOptions,
    ) -> Self {
        let (control_tx, control_rx) = mpsc::channel(16);
        let task = tokio::spawn(async move {
            run_worker(root, rx, control_rx, callback, opts).await;
        });
        Self { control_tx, task }
    }

    pub async fn flush(&self) -> MosaicResult<()> {
        let (ack_tx, ack_rx) = oneshot::channel();
        self.control_tx.send(WorkerControl::Flush(ack_tx)).await
            .map_err(|_| MosaicError::internal("persistence worker is closed"))?;
        ack_rx.await.map_err(|_| MosaicError::internal("persistence worker dropped flush acknowledgement"))?
    }

    pub async fn shutdown(self) -> MosaicResult<()> {
        let (ack_tx, ack_rx) = oneshot::channel();
        self.control_tx.send(WorkerControl::Shutdown(ack_tx)).await
            .map_err(|_| MosaicError::internal("persistence worker is closed"))?;
        let result = ack_rx.await
            .map_err(|_| MosaicError::internal("persistence worker dropped shutdown acknowledgement"))?;
        self.task.await.map_err(|error| MosaicError::internal(format!("persistence worker task failed: {error}")))?;
        result
    }
}

struct PendingWrite {
    path: ProjectPath,
    // Contract interpretation: this is the expected on-disk hash used for drift detection.
    expected_disk_hash: crate::modules::fs::Blake3Hash,
    snapshot: Arc<String>,
}

async fn run_worker(
    root: PathBuf,
    mut rx: mpsc::Receiver<PersistCommand>,
    mut control_rx: mpsc::Receiver<WorkerControl>,
    callback: Arc<dyn PersistCallback>,
    opts: PersistOptions,
) {
    let mut first_error: Option<MosaicError> = None;
    let mut last_written: HashMap<ProjectPath, crate::modules::fs::Blake3Hash> = HashMap::new();
    loop {
        tokio::select! {
            command = rx.recv() => {
                let Some(first) = command else { break };
                let mut commands = vec![first];
                tokio::time::sleep(Duration::from_millis(5)).await;
                while let Ok(command) = rx.try_recv() {
                    commands.push(command);
                }
                process_commands(&root, commands, &callback, &opts, &mut first_error, &mut last_written).await;
            }
            request = control_rx.recv() => {
                let Some(control) = request else { break };
                // Commands sent before flush() are FIFO-buffered in rx. Drain them before ack.
                tokio::time::sleep(Duration::from_millis(5)).await;
                let mut commands = Vec::new();
                while let Ok(command) = rx.try_recv() {
                    commands.push(command);
                }
                process_commands(&root, commands, &callback, &opts, &mut first_error, &mut last_written).await;
                let result = first_error.take().map_or(Ok(()), Err);
                match control {
                    WorkerControl::Flush(ack) => { let _ = ack.send(result); }
                    WorkerControl::Shutdown(ack) => { let _ = ack.send(result); break; }
                }
            }
        }
    }
}

async fn process_commands(
    root: &Path,
    commands: Vec<PersistCommand>,
    callback: &Arc<dyn PersistCallback>,
    opts: &PersistOptions,
    first_error: &mut Option<MosaicError>,
    last_written: &mut HashMap<ProjectPath, crate::modules::fs::Blake3Hash>,
) {
    let mut pending: HashMap<ProjectPath, PendingWrite> = HashMap::new();
    let mut order = Vec::new();
    for command in commands {
        match command {
            PersistCommand::Write { path, content_hash, snapshot } => {
                if !pending.contains_key(&path) {
                    order.push(path.clone());
                }
                pending.insert(path.clone(), PendingWrite {
                    path,
                    expected_disk_hash: content_hash,
                    snapshot,
                });
            }
            PersistCommand::Rename { from, to } => {
                drain_pending(root, &mut pending, &mut order, callback, opts, first_error, last_written).await;
                let result = crate::modules::fs::rename_path(&from.resolve(root), &to.resolve(root));
                record_error(result, Some(from.clone()), PersistErrorKind::WriteFailed, callback, first_error);
                let moved_hashes: Vec<_> = last_written
                    .iter()
                    .filter(|(path, _)| path.starts_with(&from))
                    .map(|(path, hash)| (path.clone(), *hash))
                    .collect();
                for (old_path, hash) in moved_hashes {
                    last_written.remove(&old_path);
                    if let Ok(suffix) = old_path.as_path().strip_prefix(from.as_path()) {
                        if let Ok(new_path) = ProjectPath::new(to.as_path().join(suffix)) {
                            last_written.insert(new_path, hash);
                        }
                    }
                }
            }
            PersistCommand::Delete { path } => {
                drain_pending(root, &mut pending, &mut order, callback, opts, first_error, last_written).await;
                let absolute = path.resolve(root);
                if absolute.exists() {
                    let result = crate::modules::fs::remove_path(&absolute);
                    record_error(result, Some(path.clone()), PersistErrorKind::WriteFailed, callback, first_error);
                }
                last_written.retain(|known_path, _| !known_path.starts_with(&path));
            }
            PersistCommand::Flush { ack } => {
                drain_pending(root, &mut pending, &mut order, callback, opts, first_error, last_written).await;
                let result = first_error.take().map_or(Ok(()), Err);
                let _ = ack.send(result);
            }
        }
    }
    drain_pending(root, &mut pending, &mut order, callback, opts, first_error, last_written).await;
}

async fn drain_pending(
    root: &Path,
    pending: &mut HashMap<ProjectPath, PendingWrite>,
    order: &mut Vec<ProjectPath>,
    callback: &Arc<dyn PersistCallback>,
    opts: &PersistOptions,
    first_error: &mut Option<MosaicError>,
    last_written: &mut HashMap<ProjectPath, crate::modules::fs::Blake3Hash>,
) {
    for path in order.drain(..) {
        if let Some(write) = pending.remove(&path) {
            let absolute = write.path.resolve(root);
            let mut last_error = None;
            if opts.verify_on_write && absolute.exists() {
                let last_worker_hash = last_written.get(&write.path).copied();
                match hash_file(&absolute) {
                    Ok(actual)
                        if actual != write.expected_disk_hash && Some(actual) != last_worker_hash =>
                    {
                        let message = "on-disk content changed since it was loaded".to_owned();
                        callback.on_error(PersistError {
                            path: Some(write.path.clone()),
                            kind: PersistErrorKind::DriftDetected,
                            message,
                        });
                        if first_error.is_none() {
                            *first_error = Some(MosaicError::Conflict {
                                path: write.path.as_path().to_path_buf(),
                                kind: crate::modules::error::ConflictKind::DirtyVsExternal,
                            });
                        }
                        continue;
                    }
                    Ok(_) => {}
                    Err(error) => last_error = Some(error),
                }
            }

            if last_error.is_none() {
                let bytes = write.snapshot.as_bytes();
                let mut attempt = 0;
                loop {
                    match write_atomic(&absolute, bytes) {
                        Ok(()) => {
                            last_error = None;
                            let written_hash = hash_bytes(bytes);
                            last_written.insert(write.path.clone(), written_hash);
                            callback.on_saved(write.path.clone(), written_hash);
                            break;
                        }
                        Err(error) if attempt < opts.max_retries => {
                            attempt += 1;
                            tokio::time::sleep(Duration::from_millis(50)).await;
                            last_error.get_or_insert(error);
                        }
                        Err(error) => {
                            last_error.get_or_insert(error);
                            break;
                        }
                    }
                }
            }

            if let Some(error) = last_error {
                callback.on_error(PersistError {
                    path: Some(write.path.clone()),
                    kind: PersistErrorKind::WriteFailed,
                    message: error.to_string(),
                });
                if first_error.is_none() {
                    *first_error = Some(error);
                }
            }
        }
    }
    pending.clear();
}

fn record_error(
    result: MosaicResult<()>,
    path: Option<ProjectPath>,
    kind: PersistErrorKind,
    callback: &Arc<dyn PersistCallback>,
    first_error: &mut Option<MosaicError>,
) {
    if let Err(error) = result {
        callback.on_error(PersistError { path, kind, message: error.to_string() });
        if first_error.is_none() {
            *first_error = Some(error);
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::fs::hash_bytes;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Collector {
        saved: Mutex<Vec<(ProjectPath, crate::modules::fs::Blake3Hash)>>,
        errors: Mutex<Vec<PersistErrorKind>>,
    }

    impl PersistCallback for Collector {
        fn on_saved(&self, path: ProjectPath, hash: crate::modules::fs::Blake3Hash) {
            self.saved.lock().unwrap().push((path, hash));
        }
        fn on_error(&self, error: PersistError) {
            self.errors.lock().unwrap().push(error.kind);
        }
    }

    #[tokio::test]
    async fn coalesces_multiple_writes_for_the_same_path() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel(16);
        let callback = Arc::new(Collector::default());
        let worker = PersistWorker::spawn(dir.path().to_path_buf(), rx, callback.clone(), PersistOptions::default());
        let path = ProjectPath::new("chapter.md").unwrap();
        let baseline = hash_bytes(&[]);
        for text in ["first", "second", "latest"] {
            tx.send(PersistCommand::Write {
                path: path.clone(),
                content_hash: baseline,
                snapshot: Arc::new(text.to_owned()),
            }).await.unwrap();
        }
        worker.flush().await.unwrap();
        assert_eq!(std::fs::read_to_string(dir.path().join("chapter.md")).unwrap(), "latest");
        assert_eq!(callback.saved.lock().unwrap().len(), 1);
        worker.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn sequential_writes_accept_the_workers_own_previous_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let path_on_disk = dir.path().join("chapter.md");
        std::fs::write(&path_on_disk, "loaded version").unwrap();
        let (tx, rx) = mpsc::channel(8);
        let callback = Arc::new(Collector::default());
        let worker = PersistWorker::spawn(dir.path().to_path_buf(), rx, callback, PersistOptions::default());
        let path = ProjectPath::new("chapter.md").unwrap();
        let original_hash = hash_bytes(b"loaded version");

        tx.send(PersistCommand::Write {
            path: path.clone(),
            content_hash: original_hash,
            snapshot: Arc::new("first snapshot".to_owned()),
        }).await.unwrap();
        worker.flush().await.unwrap();

        // The store can still carry the original baseline if the next write was
        // enqueued before the previous completion callback was observed.
        tx.send(PersistCommand::Write {
            path,
            content_hash: original_hash,
            snapshot: Arc::new("second snapshot".to_owned()),
        }).await.unwrap();
        worker.flush().await.unwrap();
        assert_eq!(std::fs::read_to_string(path_on_disk).unwrap(), "second snapshot");
        worker.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn drift_detection_does_not_overwrite_external_content() {
        let dir = tempfile::tempdir().unwrap();
        let path_on_disk = dir.path().join("chapter.md");
        std::fs::write(&path_on_disk, "external edit").unwrap();
        let (tx, rx) = mpsc::channel(8);
        let callback = Arc::new(Collector::default());
        let worker = PersistWorker::spawn(dir.path().to_path_buf(), rx, callback.clone(), PersistOptions::default());
        let path = ProjectPath::new("chapter.md").unwrap();
        tx.send(PersistCommand::Write {
            path,
            content_hash: hash_bytes(b"loaded version"),
            snapshot: Arc::new("our edit".to_owned()),
        }).await.unwrap();
        assert!(worker.flush().await.is_err());
        assert_eq!(std::fs::read_to_string(path_on_disk).unwrap(), "external edit");
        assert_eq!(callback.errors.lock().unwrap().as_slice(), &[PersistErrorKind::DriftDetected]);
        // The worker remains usable after a failed flush and can be shut down cleanly.
        assert!(worker.shutdown().await.is_ok());
    }
}
