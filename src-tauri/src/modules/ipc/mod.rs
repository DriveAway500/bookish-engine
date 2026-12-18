//! The only module (besides `lib.rs`) that depends on Tauri. Commands are thin:
//! convert DTOs, call the domain, return. Wire shapes follow `src/backend/types.ts`.

pub mod commands;
pub mod dto;
pub mod events;

use std::path::PathBuf;
use std::sync::Arc;

use crate::modules::git::{Git2Backend, GitBackend};
use crate::modules::project::{App, ProjectConfig, RecentProjects};

pub use events::spawn_event_bridge;

/// Every command the frontend may invoke (kept in sync with `generate_handler!`
/// by `tests/contract.rs`).
pub const COMMAND_NAMES: &[&str] = &[
    "project_open",
    "project_create",
    "project_close",
    "project_flush",
    "project_dirty_summary",
    "project_tree",
    "project_reconcile",
    "project_recent_list",
    "project_recent_remove",
    "file_read",
    "file_snapshot",
    "file_write",
    "file_create",
    "file_rename",
    "file_delete",
    "file_list",
    "file_resolve_conflict",
    "dir_create",
    "canvas_load",
    "canvas_reading_order",
    "canvas_save",
    "canvas_create",
    "git_status",
    "git_commit",
    "git_log",
    "git_diff",
    "git_refs",
    "git_resolve_ref",
    "git_compare",
    "git_compare_file",
    "git_file_history",
    "git_file_at",
    "git_blame",
    "git_checkout_parallel",
    "git_restore",
    "git_remote_config",
    "git_remote_add",
    "git_remote_set_url",
    "git_remote_remove",
    "git_remote_set_default",
    "git_clone",
    "git_push",
    "git_pull",
    "export_markdown",
    "export_docx",
    "import_images",
    "import_markdown",
    "asset_read",
];

/// Registers every command on the builder.
pub fn register_commands<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        commands::project::project_open,
        commands::project::project_create,
        commands::project::project_close,
        commands::project::project_flush,
        commands::project::project_dirty_summary,
        commands::project::project_tree,
        commands::project::project_reconcile,
        commands::project::project_recent_list,
        commands::project::project_recent_remove,
        commands::files::file_read,
        commands::files::file_snapshot,
        commands::files::file_write,
        commands::files::file_create,
        commands::files::file_rename,
        commands::files::file_delete,
        commands::files::file_list,
        commands::files::file_resolve_conflict,
        commands::files::dir_create,
        commands::canvas::canvas_load,
        commands::canvas::canvas_reading_order,
        commands::canvas::canvas_save,
        commands::canvas::canvas_create,
        commands::git::git_status,
        commands::git::git_commit,
        commands::git::git_log,
        commands::git::git_diff,
        commands::git::git_refs,
        commands::git::git_resolve_ref,
        commands::git::git_compare,
        commands::git::git_compare_file,
        commands::git::git_file_history,
        commands::git::git_file_at,
        commands::git::git_blame,
        commands::git::git_checkout_parallel,
        commands::git::git_restore,
        commands::git::git_remote_config,
        commands::git::git_remote_add,
        commands::git::git_remote_set_url,
        commands::git::git_remote_remove,
        commands::git::git_remote_set_default,
        commands::git::git_clone,
        commands::git::git_push,
        commands::git::git_pull,
        commands::export::export_markdown,
        commands::export::export_docx,
        commands::assets::import_images,
        commands::assets::import_markdown,
        commands::assets::asset_read,
    ])
}

/// Builds the application state: real git backend, recent projects stored in
/// `config_dir/recent_projects.json`.
pub fn new_app_state(config_dir: PathBuf) -> Arc<App> {
    let recent = Arc::new(RecentProjects::new(config_dir.join("recent_projects.json")));
    Arc::new(App::new(
        Arc::new(|| Arc::new(Git2Backend::new()) as Arc<dyn GitBackend>),
        recent,
        ProjectConfig::default(),
    ))
}
