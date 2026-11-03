use super::super::state::AppState;
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::git::{
    Author, BlameLine, CommitId, CommitInfo, DiffResult, GitAuth, GitStatus, LineRange,
    PullReport, PushReport,
};
use crate::modules::paths::ProjectPath;
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub async fn git_status(state: State<'_, AppState>) -> MosaicResult<GitStatus> {
    state.require_project()?.status()
}

#[tauri::command]
pub async fn git_commit(
    state: State<'_, AppState>,
    message: String,
    author_name: String,
    author_email: String,
) -> MosaicResult<CommitInfo> {
    state.require_project()?.commit(&message, Author { name: author_name, email: author_email }).await
}

#[tauri::command]
pub async fn git_log(
    state: State<'_, AppState>,
    limit: usize,
    offset: usize,
) -> MosaicResult<Vec<CommitInfo>> {
    let project = state.require_project()?;
    project.git().log(limit, offset)
}

#[tauri::command]
pub async fn git_diff(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> MosaicResult<DiffResult> {
    let project = state.require_project()?;
    project.git().diff(&CommitId(from), &CommitId(to))
}

#[tauri::command]
pub async fn git_file_history(
    state: State<'_, AppState>,
    path: String,
) -> MosaicResult<Vec<CommitInfo>> {
    let project = state.require_project()?;
    let path = ProjectPath::new(path)?;
    project.git().file_history(&path)
}

#[tauri::command]
pub async fn git_blame(
    state: State<'_, AppState>,
    path: String,
    start: Option<usize>,
    end: Option<usize>,
) -> MosaicResult<Vec<BlameLine>> {
    let project = state.require_project()?;
    let path = ProjectPath::new(path)?;
    let range = match (start, end) {
        (Some(start), Some(end)) if start <= end => Some(LineRange { start, end }),
        (None, None) => None,
        _ => return Err(MosaicError::internal("invalid blame line range")),
    };
    project.git().blame(&path, range)
}

#[tauri::command]
pub async fn git_checkout_parallel(state: State<'_, AppState>, commit: String) -> MosaicResult<String> {
    let project = state.require_project()?;
    Ok(project.checkout_parallel(&CommitId(commit)).await?.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn git_restore(state: State<'_, AppState>, commit: String) -> MosaicResult<()> {
    state.require_project()?.restore(&CommitId(commit)).await
}

#[tauri::command]
pub async fn git_clone(
    state: State<'_, AppState>,
    url: String,
    dest: String,
) -> MosaicResult<()> {
    let project = state.require_project()?;
    project.git().clone_repo(&url, &PathBuf::from(dest), GitAuth::None)
}

#[tauri::command]
pub async fn git_push(state: State<'_, AppState>, remote: String) -> MosaicResult<PushReport> {
    state.require_project()?.push(&remote, GitAuth::None).await
}

#[tauri::command]
pub async fn git_pull(state: State<'_, AppState>, remote: String) -> MosaicResult<PullReport> {
    state.require_project()?.pull(&remote, GitAuth::None).await
}
