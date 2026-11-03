use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::project::{ProjectHandle, RecentProjects};
use crate::modules::store::DomainEvent;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use tokio::sync::broadcast;

pub struct AppState {
    project: Mutex<Option<ProjectHandle>>,
    events_tx: broadcast::Sender<DomainEvent>,
    recent: Mutex<RecentProjects>,
}

impl AppState {
    pub fn new(events_tx: broadcast::Sender<DomainEvent>) -> Self {
        let config_dir = config_dir();
        let recent = RecentProjects::load(&config_dir).unwrap_or_default();
        Self {
            project: Mutex::new(None),
            events_tx,
            recent: Mutex::new(recent),
        }
    }

    pub fn require_project(&self) -> MosaicResult<std::sync::Arc<ProjectHandle>> {
        let guard = self.project.lock().map_err(|_| MosaicError::internal("application state lock poisoned"))?;
        guard.as_ref().map(|handle| std::sync::Arc::new(handle.clone()))
            .ok_or_else(|| MosaicError::NotAProject { path: PathBuf::new() })
    }

    pub fn set_project(&self, handle: ProjectHandle) {
        *self.project.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(handle);
    }

    pub fn take_project(&self) -> Option<ProjectHandle> {
        self.project.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take()
    }

    pub fn events_tx(&self) -> broadcast::Sender<DomainEvent> {
        self.events_tx.clone()
    }

    pub fn recent(&self) -> MutexGuard<'_, RecentProjects> {
        self.recent.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

pub(crate) fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("mosaicplus")
}
