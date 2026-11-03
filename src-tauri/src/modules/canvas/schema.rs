use crate::modules::paths::ProjectPath;
use std::collections::BTreeMap;

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CanvasMeta {
    pub folder: ProjectPath,
    pub schema_version: u32,
    #[serde(default)]
    pub pieces: BTreeMap<ProjectPath, PieceLayout>,
    #[serde(default)]
    pub connections: Vec<Connection>,
    #[serde(default)]
    pub view_state: ViewState,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PieceLayout {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(default)]
    pub collapsed: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Connection {
    pub id: u64,
    pub from: ProjectPath,
    pub to: ProjectPath,
    #[serde(default)]
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ViewState {
    #[serde(default)]
    pub pan_x: f64,
    #[serde(default)]
    pub pan_y: f64,
    #[serde(default = "default_zoom")]
    pub zoom: f64,
}

impl Default for ViewState {
    fn default() -> Self {
        Self { pan_x: 0.0, pan_y: 0.0, zoom: 1.0 }
    }
}

fn default_zoom() -> f64 {
    1.0
}

impl CanvasMeta {
    pub fn from_json(bytes: &[u8], folder: ProjectPath) -> crate::modules::error::MosaicResult<Self> {
        super::migrate::from_json(bytes, folder)
    }

    pub fn to_json(&self) -> crate::modules::error::MosaicResult<Vec<u8>> {
        let mut current = self.clone();
        current.schema_version = CURRENT_SCHEMA_VERSION;
        serde_json::to_vec(&current).map_err(|error| crate::modules::error::MosaicError::InvalidMetadata {
            folder: self.folder.as_path().to_path_buf(),
            reason: error.to_string(),
        })
    }

    pub fn validate(&self, exists: &dyn Fn(&ProjectPath) -> bool) -> crate::modules::error::MosaicResult<()> {
        super::validate::validate(self, exists)
    }

    pub fn pieces(&self) -> impl Iterator<Item = &ProjectPath> {
        self.pieces.keys()
    }

    pub fn connections(&self) -> &[Connection] {
        &self.connections
    }
}
