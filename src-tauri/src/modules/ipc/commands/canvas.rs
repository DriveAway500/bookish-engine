use super::super::state::AppState;
use crate::modules::canvas::CanvasMeta;
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::ProjectPath;
use tauri::State;

#[tauri::command]
pub async fn canvas_load(state: State<'_, AppState>, folder: String) -> MosaicResult<CanvasMeta> {
    let project = state.require_project()?;
    let folder = ProjectPath::new(folder)?;
    project.state().get_canvas(&folder)
        .ok_or_else(|| MosaicError::internal("canvas metadata not found"))
}

#[tauri::command]
pub async fn canvas_save(
    state: State<'_, AppState>,
    folder: String,
    meta: CanvasMeta,
) -> MosaicResult<()> {
    let project = state.require_project()?;
    let folder = ProjectPath::new(folder)?;
    project.state().save_canvas(&folder, meta)
}
