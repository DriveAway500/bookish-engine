//! Wire types that are not plain domain types. Field names are snake_case to
//! match `types.ts`.

use std::path::PathBuf;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::export::{ExportFormat, ExportOptions, ExportOrdering, ExportSource};
use crate::modules::paths::{DirEntry, EntryKind, ProjectPath};
use crate::modules::project::{ProjectInfo, RecentEntry};
use crate::modules::store::{DirtySummary, FileEntrySnapshot};

/// Parses a path argument; the empty string and `.` mean the project root.
pub fn path_arg(s: &str) -> MosaicResult<ProjectPath> {
    if s.is_empty() || s == "." {
        Ok(ProjectPath::root())
    } else {
        ProjectPath::new(s)
    }
}

/// Like [`path_arg`] but the root is not acceptable.
pub fn file_arg(s: &str) -> MosaicResult<ProjectPath> {
    ProjectPath::new(s)
}

/// `DirEntryDto` of the bridge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DirEntryDto {
    /// Project-relative path.
    pub path: ProjectPath,
    /// `"File"` or `"Dir"`.
    pub kind: EntryKind,
    /// Size in bytes.
    pub size: u64,
    /// Unix milliseconds.
    pub modified_ms: u64,
}

impl From<&DirEntry> for DirEntryDto {
    fn from(e: &DirEntry) -> Self {
        Self {
            path: e.path.clone(),
            kind: e.kind,
            size: e.size,
            modified_ms: e
                .modified
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0),
        }
    }
}

/// Converts a list of entries.
pub fn entries(v: &[DirEntry]) -> Vec<DirEntryDto> {
    v.iter().map(DirEntryDto::from).collect()
}

/// `ProjectInfo` of the bridge.
#[derive(Debug, Clone, Serialize)]
pub struct ProjectInfoDto {
    /// Absolute root.
    pub path: String,
    /// Folder name.
    pub name: String,
    /// Current branch.
    pub branch: Option<String>,
    /// Full tree.
    pub tree: Vec<DirEntryDto>,
    /// Save-queue counters.
    pub dirty: DirtySummary,
}

impl From<ProjectInfo> for ProjectInfoDto {
    fn from(i: ProjectInfo) -> Self {
        Self {
            path: i.path.to_string_lossy().into_owned(),
            name: i.name,
            branch: i.branch,
            tree: entries(&i.tree),
            dirty: i.dirty,
        }
    }
}

/// Extra: content plus sync flags of one file.
#[derive(Debug, Clone, Serialize)]
pub struct FileDto {
    /// Project path.
    pub path: ProjectPath,
    /// In-memory content.
    pub content: String,
    /// Hash known to be on disk.
    pub on_disk_hash: Option<String>,
    /// Has unsaved edits.
    pub dirty: bool,
    /// Collides with the disk.
    pub conflicted: bool,
    /// Cannot be edited.
    pub read_only: bool,
}

impl From<FileEntrySnapshot> for FileDto {
    fn from(s: FileEntrySnapshot) -> Self {
        Self {
            path: s.path,
            content: s.content,
            on_disk_hash: s.on_disk_hash.map(|h| h.to_hex()),
            dirty: s.dirty,
            conflicted: s.conflicted,
            read_only: s.read_only,
        }
    }
}

/// Extra: one remembered project.
#[derive(Debug, Clone, Serialize)]
pub struct RecentProjectDto {
    /// Absolute path.
    pub path: String,
    /// Display name.
    pub name: String,
    /// Last opened (Unix ms).
    pub last_opened_ms: u64,
    /// Whether the folder still exists.
    pub exists: bool,
}

impl From<RecentEntry> for RecentProjectDto {
    fn from(e: RecentEntry) -> Self {
        let exists = std::path::Path::new(&e.path).is_dir();
        Self {
            path: e.path,
            name: e.name,
            last_opened_ms: e.last_opened_ms,
            exists,
        }
    }
}

/// `ExportSource` of the bridge (`{ type: "folder" | "explicit_order", ... }`).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ExportSourceDto {
    /// All pieces of a canvas folder.
    Folder {
        /// The folder.
        folder: String,
    },
    /// Exact paths in exact order.
    ExplicitOrder {
        /// The paths.
        paths: Vec<String>,
    },
}

/// `ExportOptions` of the bridge.
#[derive(Debug, Clone, Deserialize)]
pub struct ExportOptionsDto {
    /// What to export.
    pub source: ExportSourceDto,
    /// Prepend a table of contents.
    #[serde(default)]
    pub include_toc: bool,
    /// Prefix `# ` headings with `Chapter N: `.
    #[serde(default)]
    pub number_chapters: bool,
    /// Folder ordering (extension; defaults to connections).
    #[serde(default)]
    pub ordering: ExportOrdering,
    /// Absolute output path.
    pub output: String,
}

impl ExportOptionsDto {
    /// Converts to the domain type.
    pub fn into_options(self, format: ExportFormat) -> MosaicResult<ExportOptions> {
        let source = match self.source {
            ExportSourceDto::Folder { folder } => ExportSource::Folder(path_arg(&folder)?),
            ExportSourceDto::ExplicitOrder { paths } => ExportSource::ExplicitOrder(
                paths
                    .iter()
                    .map(|p| file_arg(p))
                    .collect::<MosaicResult<Vec<_>>>()?,
            ),
        };
        if self.output.trim().is_empty() {
            return Err(MosaicError::Export {
                reason: "output path is empty".into(),
            });
        }
        Ok(ExportOptions {
            source,
            format,
            ordering: self.ordering,
            include_toc: self.include_toc,
            number_chapters: self.number_chapters,
            output: PathBuf::from(self.output),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_args() {
        assert!(path_arg("").expect("root").is_root());
        assert!(path_arg(".").expect("root").is_root());
        assert!(file_arg("").is_err());
        assert!(path_arg("../x").is_err());
    }

    #[test]
    fn export_options_match_the_ts_shape() {
        let folder: ExportOptionsDto = serde_json::from_str(
            r#"{"source":{"type":"folder","folder":"book"},"include_toc":true,"output":"/tmp/o.md"}"#,
        )
        .expect("folder");
        let o = folder.into_options(ExportFormat::Markdown).expect("opts");
        assert!(o.include_toc && !o.number_chapters);
        assert_eq!(o.ordering, ExportOrdering::Connections);
        assert!(matches!(o.source, ExportSource::Folder(p) if p.to_string_lossy() == "book"));

        let explicit: ExportOptionsDto = serde_json::from_str(
            r#"{"source":{"type":"explicit_order","paths":["a.md","b/c.md"]},"number_chapters":true,"ordering":"spatial","output":"/tmp/o.docx"}"#,
        )
        .expect("explicit");
        let o = explicit.into_options(ExportFormat::Docx).expect("opts");
        assert_eq!(o.ordering, ExportOrdering::Spatial);
        assert!(matches!(o.source, ExportSource::ExplicitOrder(v) if v.len() == 2));

        let reading_flow: ExportOptionsDto = serde_json::from_str(
            r#"{"source":{"type":"folder","folder":"book"},"ordering":"reading_flow","output":"/tmp/o.docx"}"#,
        )
        .expect("reading flow");
        assert_eq!(
            reading_flow
                .into_options(ExportFormat::Docx)
                .expect("opts")
                .ordering,
            ExportOrdering::ReadingFlow
        );

        let bad: ExportOptionsDto = serde_json::from_str(
            r#"{"source":{"type":"explicit_order","paths":["../x"]},"output":"/tmp/o"}"#,
        )
        .expect("parses");
        assert!(bad.into_options(ExportFormat::Markdown).is_err());
        let empty: ExportOptionsDto =
            serde_json::from_str(r#"{"source":{"type":"folder","folder":"a"},"output":" "}"#)
                .expect("p");
        assert!(empty.into_options(ExportFormat::Markdown).is_err());
    }

    #[test]
    fn dir_entry_dto_wire_shape() {
        let d = DirEntry {
            path: ProjectPath::new("a/b.md").expect("p"),
            kind: EntryKind::File,
            size: 3,
            modified: UNIX_EPOCH + std::time::Duration::from_millis(1500),
        };
        assert_eq!(
            serde_json::to_value(DirEntryDto::from(&d)).expect("v"),
            serde_json::json!({"path":"a/b.md","kind":"File","size":3,"modified_ms":1500})
        );
    }
}
