mod docx;
mod markdown;
mod order;

pub use order::{resolve_order, ExportSource, ExportWarning};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ExportFormat {
    Markdown,
    Docx,
}

#[derive(Clone, Debug)]
pub struct ExportOptions {
    pub source: ExportSource,
    pub format: ExportFormat,
    pub include_toc: bool,
    pub number_chapters: bool,
    pub output: std::path::PathBuf,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ExportReport {
    pub documents: usize,
    pub total_bytes: u64,
    pub warnings: Vec<ExportWarning>,
}

pub fn export(
    state: &crate::modules::store::ProjectState,
    opts: &ExportOptions,
) -> crate::modules::error::MosaicResult<ExportReport> {
    let (order, warnings) = resolve_order(state, &opts.source)?;
    let documents: Vec<_> = order.into_iter().filter_map(|path| {
        state.read_file(&path).map(|content| (path, content))
    }).collect();
    let bytes = match opts.format {
        ExportFormat::Markdown => markdown::render(&documents, opts.include_toc, opts.number_chapters).into_bytes(),
        ExportFormat::Docx => docx::render(&documents, opts.include_toc, opts.number_chapters)?,
    };
    crate::modules::fs::write_atomic(&opts.output, &bytes)?;
    Ok(ExportReport {
        documents: documents.len(),
        total_bytes: bytes.len() as u64,
        warnings,
    })
}
