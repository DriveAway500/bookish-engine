use super::{current, AppState, CmdResult};
use crate::modules::canvas::CanvasMeta;
use crate::modules::ipc::dto::file_arg;

/// Canvas metadata of a folder.
#[tauri::command]
pub async fn canvas_load(state: AppState<'_>, folder: String) -> CmdResult<CanvasMeta> {
    current(&state)
        .await?
        .state()
        .load_canvas(&file_arg(&folder)?)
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
