use super::{current, AppState, CmdResult};
use crate::modules::error::MosaicError;
use crate::modules::ipc::dto::{entries, file_arg, path_arg, DirEntryDto, FileDto};
use crate::modules::store::Resolution;

/// In-memory content of a file.
#[tauri::command]
pub async fn file_read(state: AppState<'_>, path: String) -> CmdResult<String> {
    let path = file_arg(&path)?;
    current(&state)
        .await?
        .state()
        .read_file(&path)
        .ok_or_else(|| MosaicError::not_found(path.as_path()))
}

/// Content plus dirty/conflicted/read-only flags.
#[tauri::command]
pub async fn file_snapshot(state: AppState<'_>, path: String) -> CmdResult<FileDto> {
    let path = file_arg(&path)?;
    current(&state)
        .await?
        .state()
        .file_snapshot(&path)
        .map(Into::into)
        .ok_or_else(|| MosaicError::not_found(path.as_path()))
}

/// Replaces a file's content in memory and queues it for saving.
#[tauri::command]
pub async fn file_write(state: AppState<'_>, path: String, content: String) -> CmdResult<()> {
    current(&state)
        .await?
        .state()
        .write_file(&file_arg(&path)?, content)
}

/// Creates an empty file.
#[tauri::command]
pub async fn file_create(state: AppState<'_>, path: String) -> CmdResult<()> {
    current(&state)
        .await?
        .state()
        .create_file(&file_arg(&path)?)
}

/// Renames a file or folder (canvas metadata follows).
#[tauri::command]
pub async fn file_rename(state: AppState<'_>, from: String, to: String) -> CmdResult<()> {
    current(&state)
        .await?
        .state()
        .rename(&file_arg(&from)?, &file_arg(&to)?)
}

/// Deletes a file or folder (disk side goes to the OS trash).
#[tauri::command]
pub async fn file_delete(state: AppState<'_>, path: String) -> CmdResult<()> {
    current(&state).await?.state().delete(&file_arg(&path)?)
}

/// Direct children of a directory (`""` is the root).
#[tauri::command]
pub async fn file_list(state: AppState<'_>, dir: String) -> CmdResult<Vec<DirEntryDto>> {
    let dir = path_arg(&dir)?;
    Ok(entries(&current(&state).await?.state().list_dir(&dir)))
}

/// Creates a directory.
#[tauri::command]
pub async fn dir_create(state: AppState<'_>, path: String) -> CmdResult<()> {
    current(&state).await?.state().create_dir(&file_arg(&path)?)
}

/// Settles a conflict: keep memory or take the disk version.
#[tauri::command]
pub async fn file_resolve_conflict(
    state: AppState<'_>,
    path: String,
    resolution: Resolution,
) -> CmdResult<()> {
    let path = file_arg(&path)?;
    let st = current(&state).await?.state().clone();
    tokio::task::spawn_blocking(move || st.resolve_conflict(&path, resolution))
        .await
        .map_err(|e| MosaicError::internal(format!("task failed: {e}")))?
}
