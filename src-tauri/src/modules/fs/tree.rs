use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::{DirEntry, EntryKind, ProjectPath};
use ignore::gitignore::GitignoreBuilder;
use std::path::Path;
use walkdir::{DirEntry as WalkEntry, WalkDir};

#[derive(Clone, Debug)]
pub struct ScanOptions {
    pub respect_gitignore: bool,
    pub max_depth: Option<usize>,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self { respect_gitignore: true, max_depth: None }
    }
}

pub fn scan_tree(root: &Path, opts: &ScanOptions) -> MosaicResult<Vec<DirEntry>> {
    if !root.is_dir() {
        return Err(MosaicError::NotAProject { path: root.to_path_buf() });
    }

    let gitignore = if opts.respect_gitignore {
        let mut builder = GitignoreBuilder::new(root);
        let ignore_file = root.join(".gitignore");
        if ignore_file.is_file() {
            let _ = builder.add(ignore_file);
        }
        Some(builder.build().map_err(|error| MosaicError::internal(error.to_string()))?)
    } else {
        None
    };

    let mut result = Vec::new();
    let mut walker = WalkDir::new(root).min_depth(1).follow_links(false);
    if let Some(depth) = opts.max_depth {
        walker = walker.max_depth(depth.max(1));
    }

    for item in walker.into_iter().filter_entry(|entry| should_descend(entry, root, gitignore.as_ref())) {
        let entry = item.map_err(|error| {
            let path = error.path().map(Path::to_path_buf);
            MosaicError::io_from(path, std::io::Error::other(error.to_string()))
        })?;
        let absolute = entry.path();
        let relative = absolute.strip_prefix(root).map_err(|error| MosaicError::internal(error.to_string()))?;
        if is_atomic_temp_path(absolute) {
            continue;
        }
        let path = match ProjectPath::new(relative) {
            Ok(path) => path,
            Err(_) => continue,
        };
        let metadata = entry.metadata().map_err(|error| MosaicError::io_from(Some(absolute.to_path_buf()), error.into()))?;
        let modified = metadata.modified().unwrap_or(std::time::UNIX_EPOCH);
        result.push(DirEntry {
            path,
            kind: if metadata.is_dir() { EntryKind::Dir } else { EntryKind::File },
            size: if metadata.is_file() { metadata.len() } else { 0 },
            modified,
        });
    }
    result.sort_by(|a, b| a.path.as_path().cmp(b.path.as_path()));
    Ok(result)
}

fn should_descend(entry: &WalkEntry, root: &Path, gitignore: Option<&ignore::gitignore::Gitignore>) -> bool {
    if entry.depth() == 0 {
        return true;
    }
    let path = entry.path();
    if path.components().any(|part| part.as_os_str() == ".git") || is_atomic_temp_path(path) {
        return false;
    }
    if let Some(ignore) = gitignore {
        let is_dir = entry.file_type().is_dir();
        if ignore.matched_path_or_any_parents(path, is_dir).is_ignore() {
            return false;
        }
    }
    path.starts_with(root)
}

pub(crate) fn is_atomic_temp_path(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.starts_with(".tmp") || name.ends_with(".tmp"))
        .unwrap_or(false)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_git_and_respects_gitignore() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".git/objects")).unwrap();
        std::fs::write(dir.path().join(".git/config"), "ignored").unwrap();
        std::fs::write(dir.path().join(".gitignore"), "secret.txt\n").unwrap();
        std::fs::write(dir.path().join("secret.txt"), "ignored").unwrap();
        std::fs::write(dir.path().join("visible.md"), "visible").unwrap();
        let entries = scan_tree(dir.path(), &ScanOptions { respect_gitignore: true, max_depth: None }).unwrap();
        let paths: Vec<_> = entries.iter().map(|entry| entry.path.to_string_lossy().into_owned()).collect();
        assert!(paths.iter().any(|path| path == "visible.md"));
        assert!(!paths.iter().any(|path| path.contains(".git")));
        assert!(!paths.iter().any(|path| path == "secret.txt"));
    }
}
