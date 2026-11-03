use crate::modules::error::MosaicResult;
use crate::modules::git::{GitBackend, StatusCache};
use crate::modules::persist::PersistWorker;
use crate::modules::store::ProjectState;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::{broadcast, watch, Mutex as AsyncMutex};
use tokio::task::JoinHandle;

pub(super) struct ProjectInner {
    pub root: PathBuf,
    pub state: Arc<ProjectState>,
    pub git: Arc<dyn GitBackend>,
    pub status_cache: Arc<StatusCache>,
    pub events_tx: broadcast::Sender<crate::modules::store::DomainEvent>,
    pub worker: AsyncMutex<Option<PersistWorker>>,
    pub watcher: Mutex<Option<crate::modules::fs::WatcherHandle>>,
    pub shutdown_tx: watch::Sender<bool>,
    pub background: Mutex<Vec<JoinHandle<()>>>,
}

impl ProjectInner {
    pub async fn close(&self) -> MosaicResult<()> {
        let mut worker_slot = self.worker.lock().await;
        let Some(worker) = worker_slot.take() else { return Ok(()) };

        // Flush queued changes before stopping the file watcher, then perform the
        // worker's terminal flush and release its receiver.
        let flush_result = worker.flush().await;
        if let Some(watcher) = self.watcher.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take() {
            watcher.stop();
        }
        let _ = self.shutdown_tx.send(true);

        let tasks = std::mem::take(&mut *self.background.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
        for task in tasks { let _ = task.await; }

        let shutdown_result = worker.shutdown().await;
        flush_result?;
        shutdown_result
    }
}
