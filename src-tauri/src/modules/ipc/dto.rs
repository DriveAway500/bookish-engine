use crate::modules::export::{ExportFormat, ExportOptions, ExportSource};
use crate::modules::paths::{DirEntry, EntryKind, ProjectPath};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

#[derive(Clone, Debug, Serialize)]
pub struct DirEntryDto {
    pub path: String,
    pub kind: EntryKind,
    pub size: u64,
    pub modified_ms: u128,
}

impl From<DirEntry> for DirEntryDto {
    fn from(entry: DirEntry) -> Self {
        Self {
            path: entry.path.to_string_lossy().into_owned(),
            kind: entry.kind,
            size: entry.size,
            modified_ms: entry.modified.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ProjectInfo {
    pub path: String,
    pub name: String,
    pub branch: Option<String>,
    pub tree: Vec<DirEntryDto>,
    pub dirty: crate::modules::store::DirtySummary,
}

impl ProjectInfo {
    pub fn from_handle(handle: &crate::modules::project::ProjectHandle, path: &std::path::Path) -> Self {
        let status = handle.status().ok();
        Self {
            path: path.to_string_lossy().into_owned(),
            name: path.file_name().and_then(|value| value.to_str()).unwrap_or("Project").to_owned(),
            branch: status.and_then(|value| value.branch),
            tree: handle.state().tree().into_iter().map(DirEntryDto::from).collect(),
            dirty: handle.state().dirty_summary(),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ExportSourceDto {
    Folder { folder: String },
    ExplicitOrder { paths: Vec<String> },
}

#[derive(Clone, Debug, Deserialize)]
pub struct ExportOptionsDto {
    pub source: ExportSourceDto,
    #[serde(default)]
    pub include_toc: bool,
    #[serde(default)]
    pub number_chapters: bool,
    pub output: String,
}

impl ExportOptionsDto {
    pub fn into_options(self, format: ExportFormat) -> crate::modules::error::MosaicResult<ExportOptions> {
        let source = match self.source {
            ExportSourceDto::Folder { folder } => ExportSource::Folder(ProjectPath::new(folder)?),
            ExportSourceDto::ExplicitOrder { paths } => ExportSource::ExplicitOrder(
                paths.into_iter().map(ProjectPath::new).collect::<Result<Vec<_>, _>>()?,
            ),
        };
        Ok(ExportOptions {
            source,
            format,
            include_toc: self.include_toc,
            number_chapters: self.number_chapters,
            output: PathBuf::from(self.output),
        })
    }
}
