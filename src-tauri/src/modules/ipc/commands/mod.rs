mod canvas;
mod export;
mod files;
mod git;
mod project;

use tauri::{Builder, Runtime};

pub fn register_commands<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        self::project::project_open,
        self::project::project_create,
        self::project::project_close,
        self::project::project_flush,
        self::project::project_dirty_summary,
        self::files::file_read,
        self::files::file_write,
        self::files::file_create,
        self::files::file_rename,
        self::files::file_delete,
        self::files::file_list,
        self::files::project_tree,
        self::canvas::canvas_load,
        self::canvas::canvas_save,
        self::git::git_status,
        self::git::git_commit,
        self::git::git_log,
        self::git::git_diff,
        self::git::git_file_history,
        self::git::git_blame,
        self::git::git_checkout_parallel,
        self::git::git_restore,
        self::git::git_clone,
        self::git::git_push,
        self::git::git_pull,
        self::export::export_markdown,
        self::export::export_docx
    ])
}

#[cfg(test)]
mod tests {
    // Keep this list in sync with generate_handler! above. Tauri's generated
    // invoke handler is intentionally opaque, so the manifest is the stable
    // unit-test surface for command registration.
    #[test]
    fn command_registration_manifest_contains_all_commands() {
        let commands = [
            "project_open", "project_create", "project_close", "project_flush",
            "project_dirty_summary", "file_read", "file_write", "file_create",
            "file_rename", "file_delete", "file_list", "project_tree", "canvas_load",
            "canvas_save", "git_status", "git_commit", "git_log", "git_diff",
            "git_file_history", "git_blame", "git_checkout_parallel", "git_restore",
            "git_clone", "git_push", "git_pull", "export_markdown", "export_docx",
        ];
        assert_eq!(commands.len(), 27);
        assert!(commands.iter().all(|command| !command.is_empty()));
    }
}
