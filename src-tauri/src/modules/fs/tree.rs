use std::path::Path;
use std::time::UNIX_EPOCH;

use ignore::WalkBuilder;

use super::atomic::TEMP_PREFIX;
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::{DirEntry, EntryKind, ProjectPath};

/// Options for [`scan_tree`].
#[derive(Debug, Clone, Copy, Default)]
pub struct ScanOptions {
    /// Honor `.gitignore` (works without a git repository).
    pub respect_gitignore: bool,
    /// Optional maximum depth below the root.
    pub max_depth: Option<usize>,
}

/// Recursively lists files and directories under `root` (root excluded),
/// sorted by path. Never follows symlinks; skips `.git/`, temp files and names
/// that cannot be represented as a [`ProjectPath`].
pub fn scan_tree(root: &Path, opts: &ScanOptions) -> MosaicResult<Vec<DirEntry>> {
    let meta = std::fs::metadata(root).map_err(|e| MosaicError::io_from(Some(root.into()), e))?;
    if !meta.is_dir() {
        return Err(MosaicError::NotAProject { path: root.into() });
    }
    let mut builder = WalkBuilder::new(root);
    builder
        .follow_links(false)
        .hidden(false)
        .require_git(false)
        .git_ignore(opts.respect_gitignore)
        .git_global(false)
        .git_exclude(false)
        .ignore(false)
        .parents(false)
        .max_depth(opts.max_depth.map(|d| d.saturating_add(0)))
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !(name == ".git" || name.starts_with(TEMP_PREFIX))
        });

    let mut out = Vec::new();
    for item in builder.build() {
        let entry = match item {
            Ok(e) => e,
            Err(err) => {
                tracing::debug!("scan_tree: skipping unreadable entry: {err}");
                continue;
            }
        };
        if entry.depth() == 0 {
            continue;
        }
        let ft = match entry.file_type() {
            Some(ft) => ft,
            None => continue,
        };
        let kind = if ft.is_dir() {
            EntryKind::Dir
        } else if ft.is_file() {
            EntryKind::File
        } else {
            continue; // symlinks and special files are never followed or listed
        };
        let rel = match entry.path().strip_prefix(root) {
            Ok(r) => r,
            Err(_) => continue,
        };
        let path = match ProjectPath::new(rel) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let (size, modified) = match entry.metadata() {
            Ok(m) => (
                if kind == EntryKind::File { m.len() } else { 0 },
                m.modified().unwrap_or(UNIX_EPOCH),
            ),
            Err(_) => (0, UNIX_EPOCH),
        };
        out.push(DirEntry {
            path,
            kind,
            size,
            modified,
        });
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn paths(v: &[DirEntry]) -> Vec<String> {
        v.iter()
            .map(|e| e.path.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn lists_files_and_empty_dirs_sorted_skipping_git_and_temp() {
        let d = tempfile::tempdir().expect("tmp");
        let r = d.path();
        fs::create_dir_all(r.join(".git/objects")).expect("mk");
        fs::create_dir_all(r.join("empty")).expect("mk");
        fs::create_dir_all(r.join("b")).expect("mk");
        fs::write(r.join("b/x.md"), "x").expect("w");
        fs::write(r.join("a.md"), "a").expect("w");
        fs::write(r.join(format!("{TEMP_PREFIX}abc")), "t").expect("w");
        fs::write(r.join(".git/HEAD"), "ref").expect("w");
        let v = scan_tree(r, &ScanOptions::default()).expect("scan");
        assert_eq!(paths(&v), ["a.md", "b", "b/x.md", "empty"]);
        assert_eq!(v[1].kind, EntryKind::Dir);
        assert_eq!(v[0].size, 1);
    }

    #[test]
    fn honors_gitignore_without_a_repo() {
        let d = tempfile::tempdir().expect("tmp");
        let r = d.path();
        fs::write(r.join(".gitignore"), "secret.md\nbuild/\n").expect("w");
        fs::write(r.join("secret.md"), "s").expect("w");
        fs::write(r.join("ok.md"), "o").expect("w");
        fs::create_dir_all(r.join("build")).expect("mk");
        fs::write(r.join("build/o.md"), "o").expect("w");
        let on = scan_tree(
            r,
            &ScanOptions {
                respect_gitignore: true,
                max_depth: None,
            },
        )
        .expect("s");
        assert_eq!(paths(&on), [".gitignore", "ok.md"]);
        let off = scan_tree(r, &ScanOptions::default()).expect("s");
        assert!(paths(&off).contains(&"secret.md".to_string()));
    }

    #[test]
    fn rejects_non_directory_root() {
        let d = tempfile::tempdir().expect("tmp");
        let f = d.path().join("f");
        fs::write(&f, "x").expect("w");
        assert!(matches!(
            scan_tree(&f, &ScanOptions::default()),
            Err(MosaicError::NotAProject { .. })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_not_followed_or_listed() {
        let d = tempfile::tempdir().expect("tmp");
        let outside = tempfile::tempdir().expect("o");
        fs::write(outside.path().join("secret.md"), "s").expect("w");
        std::os::unix::fs::symlink(outside.path(), d.path().join("link")).expect("ln");
        let v = scan_tree(d.path(), &ScanOptions::default()).expect("s");
        assert!(v.is_empty());
    }
}
