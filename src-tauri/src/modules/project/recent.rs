use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::fs::{read_with_limit, write_atomic};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecentProject {
    pub path: PathBuf,
    pub name: String,
    pub last_opened: SystemTime,
}

#[derive(Default, Serialize, Deserialize)]
pub struct RecentProjects {
    items: Vec<RecentProject>,
}

impl RecentProjects {
    pub fn load(config_dir: &Path) -> MosaicResult<Self> {
        let path = config_dir.join("recent-projects.json");
        if !crate::modules::fs::is_file(&path) {
            return Ok(Self::default());
        }
        let loaded = read_with_limit(&path, 1024 * 1024)?;
        serde_json::from_str(&loaded.content).map_err(|error| MosaicError::internal(format!("invalid recent-projects file: {error}")))
    }

    pub fn list(&self) -> &[RecentProject] {
        &self.items
    }

    pub fn add(&mut self, path: PathBuf, name: String) {
        let now = SystemTime::now();
        if let Some(existing) = self.items.iter_mut().find(|item| item.path == path) {
            existing.name = name;
            existing.last_opened = now;
        } else {
            self.items.push(RecentProject { path, name, last_opened: now });
        }
        self.items.sort_by(|a, b| b.last_opened.cmp(&a.last_opened));
    }

    pub fn save(&self, config_dir: &Path) -> MosaicResult<()> {
        crate::modules::fs::create_dir_all(config_dir)?;
        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|error| MosaicError::internal(format!("could not serialize recent projects: {error}")))?;
        write_atomic(&config_dir.join("recent-projects.json"), &bytes)
    }
}
