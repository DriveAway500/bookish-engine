use super::{current, AppState, CmdResult};
use crate::modules::export::{ExportFormat, ExportReport};
use crate::modules::ipc::dto::ExportOptionsDto;

async fn run(
    state: &AppState<'_>,
    opts: ExportOptionsDto,
    format: ExportFormat,
) -> CmdResult<ExportReport> {
    let options = opts.into_options(format)?;
    current(state).await?.export(options, format).await
}

/// Exports pieces as one Markdown file.
#[tauri::command]
pub async fn export_markdown(
    state: AppState<'_>,
    opts: ExportOptionsDto,
) -> CmdResult<ExportReport> {
    run(&state, opts, ExportFormat::Markdown).await
}

/// Exports pieces as a Word document.
#[tauri::command]
pub async fn export_docx(state: AppState<'_>, opts: ExportOptionsDto) -> CmdResult<ExportReport> {
    run(&state, opts, ExportFormat::Docx).await
}
