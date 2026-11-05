//! Validated, portable, project-relative paths.

mod dir_entry;
mod project_path;

pub use dir_entry::{DirEntry, EntryKind};
pub use project_path::ProjectPath;
