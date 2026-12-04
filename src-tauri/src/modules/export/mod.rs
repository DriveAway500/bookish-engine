//! Read-only export of pieces to Markdown or DOCX. Reads from the store so
//! unsaved edits are included; writes only the requested output file.

mod docx;
mod markdown;
mod order;

use std::path::{Component, PathBuf};

use serde::Serialize;

use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::fs;
use crate::modules::paths::ProjectPath;
use crate::modules::store::ProjectState;

pub use order::{resolve_order, resolve_reading_flow};

/// Which pieces to export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportSource {
    /// Markdown files and non-empty directory nodes in a canvas folder; directories are expanded recursively.
    Folder(ProjectPath),
    /// Exactly these paths, in this order.
    ExplicitOrder(Vec<ProjectPath>),
}

/// Output format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    /// Concatenated Markdown.
    Markdown,
    /// Word document.
    Docx,
}

/// How pieces of a folder are ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportOrdering {
    /// Linear order over directed precedence connections (`A -> B` means A precedes B).
    #[default]
    Connections,
    /// Reading order by position on the canvas.
    Spatial,
    /// By path.
    Alphabetical,
    /// Connected reading-flow ordering for the Books domain.
    ReadingFlow,
}

/// Export request.
#[derive(Debug, Clone)]
pub struct ExportOptions {
    /// Pieces to export.
    pub source: ExportSource,
    /// Output format.
    pub format: ExportFormat,
    /// Ordering for folder sources.
    pub ordering: ExportOrdering,
    /// Prepend a table of contents.
    pub include_toc: bool,
    /// Prefix top-level headings with `Chapter N: `.
    pub number_chapters: bool,
    /// Absolute output path.
    pub output: PathBuf,
}

/// Non-fatal problem found while exporting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExportWarning {
    /// A requested piece does not exist.
    MissingDocument {
        /// The missing piece.
        path: ProjectPath,
    },
    /// The canvas has no exportable pieces.
    EmptyCanvas {
        /// The canvas folder.
        path: ProjectPath,
    },
    /// A piece that is not Markdown was skipped.
    SkippedNonMarkdown {
        /// The skipped piece.
        path: ProjectPath,
    },
    /// A connection cycle was broken at this piece.
    CycleBroken {
        /// Where the cycle was cut.
        path: ProjectPath,
    },
    /// A piece has multiple outgoing connections.
    Branch {
        /// The piece where the branch starts.
        path: ProjectPath,
        /// Connected successor pieces.
        targets: Vec<ProjectPath>,
    },
    /// A piece has multiple incoming connections.
    Merge {
        /// The piece where branches converge.
        path: ProjectPath,
        /// Connected predecessor pieces.
        sources: Vec<ProjectPath>,
    },
    /// The connected canvas contains multiple weakly connected components.
    DisconnectedComponents {
        /// One representative piece from each component.
        roots: Vec<ProjectPath>,
    },
}

/// Resolution status of one canvas connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeResolutionStatus {
    /// The source appears before the target in the linear document.
    Respected,
    /// The linear resolver could not preserve the connection's precedence.
    Overridden,
}

/// Per-connection result produced by the linear resolver.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EdgeResolution {
    /// Stable connection identifier within its canvas.
    pub connection_id: u64,
    /// Whether the connection's ordering was preserved.
    pub status: EdgeResolutionStatus,
    /// Machine-readable reason for an overridden connection.
    pub reason: Option<String>,
}

/// Generated Books reading order and non-fatal graph warnings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReadingOrderReport {
    /// Markdown document occurrences in the resolved linear sequence. Nested directories are expanded and paths may repeat.
    pub paths: Vec<ProjectPath>,
    /// Graph and document issues found while building the sequence.
    pub warnings: Vec<ExportWarning>,
    /// Edge statuses for connections on the requested canvas.
    pub edge_resolutions: Vec<EdgeResolution>,
}

/// Summary of a finished export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportReport {
    /// Documents written.
    pub documents: usize,
    /// Size of the output file.
    pub total_bytes: u64,
    /// Problems found.
    pub warnings: Vec<ExportWarning>,
}

fn export_err(reason: impl Into<String>) -> MosaicError {
    MosaicError::Export {
        reason: reason.into(),
    }
}

/// Renders the selected pieces and writes the output file atomically.
pub fn export(state: &ProjectState, opts: &ExportOptions) -> MosaicResult<ExportReport> {
    if !opts.output.is_absolute() {
        return Err(export_err("output path must be absolute"));
    }
    if opts
        .output
        .components()
        .any(|c| matches!(c, Component::Normal(n) if n == ".git"))
    {
        return Err(export_err("output cannot be inside .git"));
    }
    let (order, mut warnings) = resolve_order(state, &opts.source, opts.ordering)?;
    let mut docs: Vec<(ProjectPath, String)> = Vec::with_capacity(order.len());
    for path in order {
        match state.read_file(&path) {
            Some(content) => docs.push((path, content)),
            None => warnings.push(ExportWarning::MissingDocument { path }),
        }
    }
    if docs.is_empty() {
        return Err(export_err("there are no documents to export"));
    }
    let bytes = match opts.format {
        ExportFormat::Markdown => {
            markdown::render(&docs, opts.include_toc, opts.number_chapters).into_bytes()
        }
        ExportFormat::Docx => docx::render(&docs, opts.include_toc, opts.number_chapters)?,
    };
    fs::write_atomic(&opts.output, &bytes)?;
    Ok(ExportReport {
        documents: docs.len(),
        total_bytes: bytes.len() as u64,
        warnings,
    })
}

#[cfg(test)]
mod tests;
