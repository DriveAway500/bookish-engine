use std::path::Path;

use git2::{Delta, DiffFindOptions, DiffFlags, DiffOptions, Patch, Repository, Tree};

use super::backend::{DiffResult, FileDiff};
use crate::modules::canvas::{diff_canvases, CanvasMeta};
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::{layout, ProjectPath};

fn err(e: git2::Error) -> MosaicError {
    MosaicError::git("diff", e.message())
}

fn blob_bytes(repo: &Repository, tree: &Tree<'_>, path: &Path) -> Option<Vec<u8>> {
    let entry = tree.get_path(path).ok()?;
    let blob = repo.find_blob(entry.id()).ok()?;
    Some(blob.content().to_vec())
}

/// Canvas diff for a metadata file; `None` if either side fails to parse.
pub(super) fn canvas_diff(
    repo: &Repository,
    from: &Tree<'_>,
    to: &Tree<'_>,
    old_path: &Path,
    new_path: &Path,
    path: &ProjectPath,
) -> Option<crate::modules::canvas::CanvasDiff> {
    let folder = layout::canvas_folder(path)?;
    let side = |tree: &Tree<'_>, p: &Path| -> Option<CanvasMeta> {
        match blob_bytes(repo, tree, p) {
            Some(bytes) => CanvasMeta::from_json(&bytes, folder.clone()).ok(),
            None => Some(CanvasMeta::new(folder.clone())),
        }
    };
    let a = side(from, old_path)?;
    let b = side(to, new_path)?;
    Some(diff_canvases(&a, &b))
}

pub(super) fn diff_trees(
    repo: &Repository,
    from: &Tree<'_>,
    to: &Tree<'_>,
) -> MosaicResult<DiffResult> {
    let mut opts = DiffOptions::new();
    let mut diff = repo
        .diff_tree_to_tree(Some(from), Some(to), Some(&mut opts))
        .map_err(err)?;
    diff.find_similar(Some(DiffFindOptions::new().renames(true)))
        .map_err(err)?;

    let mut files = Vec::new();
    for idx in 0..diff.deltas().len() {
        let (path, old_path, new_path, binary_hint) = {
            let delta = match diff.get_delta(idx) {
                Some(d) => d,
                None => continue,
            };
            let new_p = delta.new_file().path().map(Path::to_path_buf);
            let old_p = delta.old_file().path().map(Path::to_path_buf);
            let shown = if delta.status() == Delta::Deleted {
                old_p.clone()
            } else {
                new_p.clone()
            };
            let shown = match shown.or_else(|| old_p.clone()) {
                Some(s) => s,
                None => continue,
            };
            (
                shown.clone(),
                old_p.unwrap_or_else(|| shown.clone()),
                new_p.unwrap_or(shown),
                delta.flags().contains(DiffFlags::BINARY),
            )
        };
        let project_path = match ProjectPath::new(&path) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let textual = match Patch::from_diff(&diff, idx).map_err(err)? {
            Some(mut patch) => {
                let binary = binary_hint || patch.delta().flags().contains(DiffFlags::BINARY);
                if binary {
                    "Binary files differ".to_string()
                } else {
                    patch
                        .to_buf()
                        .map_err(err)?
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| "Binary files differ".to_string())
                }
            }
            None => String::new(),
        };
        let canvas = if layout::canvas_folder(&project_path).is_some() {
            canvas_diff(repo, from, to, &old_path, &new_path, &project_path)
        } else {
            None
        };
        files.push(FileDiff {
            path: project_path,
            textual,
            canvas,
        });
    }
    Ok(DiffResult { files })
}
