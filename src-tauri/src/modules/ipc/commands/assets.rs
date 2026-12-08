use std::path::PathBuf;

use super::{current, AppState, CmdResult};
use crate::modules::ipc::dto::{file_arg, path_arg};
use crate::modules::project::ImportReport;

/// Copies external image files (absolute paths picked by the user) into the
/// project folder `folder`. GIFs are stored as the PNG of their first frame.
#[tauri::command]
pub async fn import_images(
    state: AppState<'_>,
    folder: String,
    sources: Vec<String>,
) -> CmdResult<ImportReport> {
    let folder = path_arg(&folder)?;
    let sources = sources.into_iter().map(PathBuf::from).collect();
    current(&state).await?.import_images(&folder, sources).await
}

/// Copies external Markdown files into `folder`, together with the local
/// images they reference.
#[tauri::command]
pub async fn import_markdown(
    state: AppState<'_>,
    folder: String,
    sources: Vec<String>,
) -> CmdResult<ImportReport> {
    let folder = path_arg(&folder)?;
    let sources = sources.into_iter().map(PathBuf::from).collect();
    current(&state)
        .await?
        .import_markdown(&folder, sources)
        .await
}

/// Raw bytes of a project image, as the preview shows it (a GIF is returned as
/// the PNG of its first frame, so it never animates).
#[tauri::command]
pub async fn asset_read(state: AppState<'_>, path: String) -> CmdResult<tauri::ipc::Response> {
    let path = file_arg(&path)?;
    let asset = current(&state).await?.read_asset(&path).await?;
    Ok(tauri::ipc::Response::new(asset.bytes))
}
