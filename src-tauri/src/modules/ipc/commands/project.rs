use super::super::dto::ProjectInfo;
use super::super::state::{config_dir, AppState};
use crate::modules::error::MosaicResult;
use crate::modules::project::ProjectHandle;
use crate::modules::store::DirtySummary;
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub async fn project_open(state: State<'_, AppState>, path: String) -> MosaicResult<ProjectInfo> {
    let root = PathBuf::from(path);
    if let Some(previous) = state.take_project() {
        previous.close().await?;
    }
    let handle = ProjectHandle::open(root.clone(), state.events_tx()).await?;
    let info = ProjectInfo::from_handle(&handle, &root);
    state.recent().add(root, info.name.clone());
    state.recent().save(&config_dir())?;
    state.set_project(handle);
    Ok(info)
}

#[tauri::command]
pub async fn project_create(state: State<'_, AppState>, path: String) -> MosaicResult<ProjectInfo> {
    let root = PathBuf::from(path);
    if let Some(previous) = state.take_project() {
        previous.close().await?;
    }
    let handle = ProjectHandle::create(root.clone(), state.events_tx()).await?;
    let info = ProjectInfo::from_handle(&handle, &root);
    state.recent().add(root, info.name.clone());
    state.recent().save(&config_dir())?;
    state.set_project(handle);
    Ok(info)
}

#[tauri::command]
pub async fn project_close(state: State<'_, AppState>) -> MosaicResult<()> {
    let handle = state.take_project().ok_or_else(|| crate::modules::error::MosaicError::NotAProject {
        path: PathBuf::new(),
    })?;
    handle.close().await
}

#[tauri::command]
pub async fn project_flush(state: State<'_, AppState>) -> MosaicResult<()> {
    state.require_project()?.flush().await
}

#[tauri::command]
pub async fn project_dirty_summary(state: State<'_, AppState>) -> MosaicResult<DirtySummary> {
    Ok(state.require_project()?.state().dirty_summary())
}
