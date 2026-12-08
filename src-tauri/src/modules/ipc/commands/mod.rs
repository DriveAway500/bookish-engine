//! Tauri commands, grouped like `commands.ts`.

/// Image import and asset commands.
pub mod assets;
/// Canvas commands.
pub mod canvas;
/// Export commands.
pub mod export;
/// File and directory commands.
pub mod files;
/// Git commands.
pub mod git;
/// Project lifecycle commands.
pub mod project;

use std::sync::Arc;

use crate::modules::error::MosaicError;
use crate::modules::project::{App, Project};

/// Result type of every command; `MosaicError` serializes as `{code,message,details}`.
pub type CmdResult<T> = Result<T, MosaicError>;

/// Shorthand for the managed application state.
pub type AppState<'a> = tauri::State<'a, Arc<App>>;

pub(super) async fn current(app: &AppState<'_>) -> CmdResult<Arc<Project>> {
    app.current().await
}
