use super::super::dto::DirEntryDto;
use super::super::state::AppState;
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::ProjectPath;
use tauri::State;

#[tauri::command]
pub async fn file_read(state: State<'_, AppState>, path: String) -> MosaicResult<String> {
    let project = state.require_project()?;
    let path = ProjectPath::new(path)?;
    project.state().read_file(&path)
        .ok_or_else(|| MosaicError::internal("not found"))
}

#[tauri::command]
pub async fn file_write(state: State<'_, AppState>, path: String, content: String) -> MosaicResult<()> {
    let project = state.require_project()?;
    let path = ProjectPath::new(path)?;
    project.state().write_file(&path, content)
}

#[tauri::command]
pub async fn file_create(state: State<'_, AppState>, path: String) -> MosaicResult<()> {
    let project = state.require_project()?;
    let path = ProjectPath::new(path)?;
    project.state().create_file(&path)
}

#[tauri::command]
pub async fn file_rename(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> MosaicResult<()> {
    let project = state.require_project()?;
    let from = ProjectPath::new(from)?;
    let to = ProjectPath::new(to)?;
    project.state().rename(&from, &to)
}

#[tauri::command]
pub async fn file_delete(state: State<'_, AppState>, path: String) -> MosaicResult<()> {
    let project = state.require_project()?;
    let path = ProjectPath::new(path)?;
    project.state().delete(&path)
}

#[tauri::command]
pub async fn file_list(state: State<'_, AppState>, dir: String) -> MosaicResult<Vec<DirEntryDto>> {
    let project = state.require_project()?;
    let dir = if dir.is_empty() { ProjectPath::root() } else { ProjectPath::new(dir)? };
    Ok(project.state().list_dir(&dir).into_iter().map(DirEntryDto::from).collect())
}

#[tauri::command]
pub async fn project_tree(state: State<'_, AppState>) -> MosaicResult<Vec<DirEntryDto>> {
    let project = state.require_project()?;
    Ok(project.state().tree().into_iter().map(DirEntryDto::from).collect())
}
