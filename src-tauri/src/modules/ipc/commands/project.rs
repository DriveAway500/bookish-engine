use std::path::PathBuf;

use tauri::{AppHandle, Runtime};

use super::{current, AppState, CmdResult};
use crate::modules::ipc::dto::{entries, DirEntryDto, ProjectInfoDto, RecentProjectDto};
use crate::modules::ipc::events;
use crate::modules::store::{DirtySummary, ReconcileReport};

/// Opens a project folder (closing any previous one) and returns its snapshot.
#[tauri::command]
pub async fn project_open<R: Runtime>(
    app: AppHandle<R>,
    state: AppState<'_>,
    path: String,
) -> CmdResult<ProjectInfoDto> {
    let (project, info) = state.open(&PathBuf::from(path)).await?;
    events::forward(app, &project);
    Ok(info.into())
}

/// Creates a project in a new or empty folder and opens it.
#[tauri::command]
pub async fn project_create<R: Runtime>(
    app: AppHandle<R>,
    state: AppState<'_>,
    path: String,
) -> CmdResult<ProjectInfoDto> {
    let (project, info) = state.create(&PathBuf::from(path)).await?;
    events::forward(app, &project);
    Ok(info.into())
}

/// Flushes and closes the open project. Without `force`, a failing flush keeps
/// the project open and returns the error; with `force` it closes regardless.
#[tauri::command]
pub async fn project_close(state: AppState<'_>, force: Option<bool>) -> CmdResult<()> {
    state.close(force.unwrap_or(false)).await
}

/// Writes every pending edit to disk.
#[tauri::command]
pub async fn project_flush(state: AppState<'_>) -> CmdResult<()> {
    current(&state).await?.flush().await
}

/// Save-queue counters.
#[tauri::command]
pub async fn project_dirty_summary(state: AppState<'_>) -> CmdResult<DirtySummary> {
    Ok(current(&state).await?.state().dirty_summary())
}

/// The whole project tree from memory.
#[tauri::command]
pub async fn project_tree(state: AppState<'_>) -> CmdResult<Vec<DirEntryDto>> {
    Ok(entries(&current(&state).await?.state().tree()))
}

/// Forces a full comparison with the disk.
#[tauri::command]
pub async fn project_reconcile(state: AppState<'_>) -> CmdResult<ReconcileReport> {
    current(&state).await?.reconcile().await
}

/// Recently opened projects, most recent first.
#[tauri::command]
pub async fn project_recent_list(state: AppState<'_>) -> CmdResult<Vec<RecentProjectDto>> {
    Ok(state.recent().list().into_iter().map(Into::into).collect())
}

/// Forgets a recent project.
#[tauri::command]
pub async fn project_recent_remove(state: AppState<'_>, path: String) -> CmdResult<()> {
    state.recent().remove(&path)
}
