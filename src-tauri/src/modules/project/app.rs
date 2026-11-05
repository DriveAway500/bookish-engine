use std::path::Path;
use std::sync::Arc;

use tokio::sync::Mutex;

use super::{Project, ProjectConfig, ProjectInfo, RecentProjects};
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::git::GitBackend;

type GitFactory = Arc<dyn Fn() -> Arc<dyn GitBackend> + Send + Sync>;

/// Application-wide state: at most one open project.
pub struct App {
    current: Mutex<Option<Arc<Project>>>,
    git_factory: GitFactory,
    recent: Arc<RecentProjects>,
    config: ProjectConfig,
}

impl App {
    /// Creates the application state.
    pub fn new(
        git_factory: GitFactory,
        recent: Arc<RecentProjects>,
        config: ProjectConfig,
    ) -> Self {
        Self {
            current: Mutex::new(None),
            git_factory,
            recent,
            config,
        }
    }

    /// Recent-projects store.
    pub fn recent(&self) -> &Arc<RecentProjects> {
        &self.recent
    }

    /// A fresh git backend (used for operations without an open project, e.g. clone).
    pub fn new_git(&self) -> Arc<dyn GitBackend> {
        (self.git_factory)()
    }

    /// The open project, or `NoProjectOpen`.
    pub async fn current(&self) -> MosaicResult<Arc<Project>> {
        self.current
            .lock()
            .await
            .clone()
            .ok_or(MosaicError::NoProjectOpen)
    }

    /// Opens `path`. A previously open project is flushed and closed first; if
    /// that flush fails the previous project stays open and the error is returned.
    pub async fn open(&self, path: &Path) -> MosaicResult<(Arc<Project>, ProjectInfo)> {
        let mut slot = self.current.lock().await;
        if let Some(prev) = slot.as_ref() {
            prev.flush().await?;
        }
        if let Some(prev) = slot.take() {
            prev.close().await?;
        }
        let project = Project::open(path, (self.git_factory)(), self.config.clone()).await?;
        let info = project.info().await?;
        if let Err(e) = self.recent.touch(project.root(), &info.name) {
            tracing::warn!("could not update recent projects: {e}");
        }
        *slot = Some(project.clone());
        Ok((project, info))
    }

    /// Creates a new project in a non-existent or empty folder (git-initialized) and opens it.
    pub async fn create(&self, path: &Path) -> MosaicResult<(Arc<Project>, ProjectInfo)> {
        use crate::modules::fs::{self, Probe};
        match fs::probe(path)? {
            Probe::Missing => {}
            Probe::Dir if fs::dir_is_empty(path)? => {}
            _ => {
                return Err(MosaicError::AlreadyExists {
                    path: path.to_path_buf(),
                })
            }
        }
        fs::create_dir(path)?;
        self.open(path).await
    }

    /// Closes the open project. Without `force`, a failing flush keeps it open
    /// and returns the error; with `force` it is closed regardless.
    pub async fn close(&self, force: bool) -> MosaicResult<()> {
        let mut slot = self.current.lock().await;
        let project = match slot.as_ref() {
            Some(p) => p.clone(),
            None => return Ok(()),
        };
        if !force {
            project.flush().await?;
        }
        slot.take();
        project.close().await
    }
}
