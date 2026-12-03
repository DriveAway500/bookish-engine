use super::{current, AppState, CmdResult};
use crate::modules::canvas::CanvasMeta;
use crate::modules::export::{resolve_order, ExportOrdering, ExportSource};
use crate::modules::ipc::dto::file_arg;
use crate::modules::paths::ProjectPath;

/// Canvas metadata of a folder.
#[tauri::command]
pub async fn canvas_load(state: AppState<'_>, folder: String) -> CmdResult<CanvasMeta> {
    current(&state)
        .await?
        .state()
        .load_canvas(&file_arg(&folder)?)
}

/// Reading order generated from the folder canvas connections.
#[tauri::command]
pub async fn canvas_reading_order(
    state: AppState<'_>,
    folder: String,
) -> CmdResult<Vec<ProjectPath>> {
    let project = current(&state).await?;
    let source = ExportSource::Folder(file_arg(&folder)?);
    let (paths, _) = resolve_order(
        project.state().as_ref(),
        &source,
        ExportOrdering::Connections,
    )?;
    Ok(paths)
}

/// Validates and saves canvas metadata.
#[tauri::command]
pub async fn canvas_save(state: AppState<'_>, folder: String, meta: CanvasMeta) -> CmdResult<()> {
    current(&state)
        .await?
        .state()
        .save_canvas(&file_arg(&folder)?, meta)
}

/// Creates a canvas (and its folder if needed).
#[tauri::command]
pub async fn canvas_create(state: AppState<'_>, folder: String) -> CmdResult<CanvasMeta> {
    current(&state)
        .await?
        .state()
        .create_canvas(&file_arg(&folder)?)
}
