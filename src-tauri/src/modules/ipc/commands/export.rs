use super::super::dto::ExportOptionsDto;
use super::super::state::AppState;
use crate::modules::error::MosaicResult;
use crate::modules::export::{export, ExportFormat, ExportReport};
use tauri::State;

#[tauri::command]
pub async fn export_markdown(
    state: State<'_, AppState>,
    opts: ExportOptionsDto,
) -> MosaicResult<ExportReport> {
    let project = state.require_project()?;
    let opts = opts.into_options(ExportFormat::Markdown)?;
    export(project.state().as_ref(), &opts)
}

#[tauri::command]
pub async fn export_docx(
    state: State<'_, AppState>,
    opts: ExportOptionsDto,
) -> MosaicResult<ExportReport> {
    let project = state.require_project()?;
    let opts = opts.into_options(ExportFormat::Docx)?;
    export(project.state().as_ref(), &opts)
}
