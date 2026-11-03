use super::backend::{CommitId, DiffResult, FileDiff};
use crate::modules::canvas::{diff_canvases, CanvasMeta};
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::ProjectPath;
use git2::{DiffFormat, DiffOptions, Oid, Repository, Tree};
use std::fmt::Write as FmtWrite;

pub(super) fn diff_commits(repo: &Repository, from: &CommitId, to: &CommitId) -> MosaicResult<DiffResult> {
    let from_oid = Oid::from_str(&from.0).map_err(|error| MosaicError::git("parse diff commit", error))?;
    let to_oid = Oid::from_str(&to.0).map_err(|error| MosaicError::git("parse diff commit", error))?;
    let from_commit = repo.find_commit(from_oid).map_err(|error| MosaicError::git("find diff commit", error))?;
    let to_commit = repo.find_commit(to_oid).map_err(|error| MosaicError::git("find diff commit", error))?;
    let old_tree = from_commit.tree().map_err(|error| MosaicError::git("read old tree", error))?;
    let new_tree = to_commit.tree().map_err(|error| MosaicError::git("read new tree", error))?;

    let mut options = DiffOptions::new();
    let diff = repo.diff_tree_to_tree(Some(&old_tree), Some(&new_tree), Some(&mut options))
        .map_err(|error| MosaicError::git("build diff", error))?;
    let mut output = Vec::new();
    for delta in diff.deltas() {
        let raw_path = delta.new_file().path().or_else(|| delta.old_file().path());
        let Some(raw_path) = raw_path else { continue };
        let Ok(path) = ProjectPath::new(raw_path) else { continue };
        let mut file_options = DiffOptions::new();
        file_options.pathspec(path.as_path());
        let file_diff = repo.diff_tree_to_tree(Some(&old_tree), Some(&new_tree), Some(&mut file_options))
            .map_err(|error| MosaicError::git("build file diff", error))?;
        let mut textual = String::new();
        file_diff.print(DiffFormat::Patch, |_delta, _hunk, line| {
            if let Ok(value) = std::str::from_utf8(line.content()) {
                let _ = textual.write_str(value);
            }
            true
        }).map_err(|error| MosaicError::git("render file diff", error))?;

        let canvas = if path.is_canvas_metadata() {
            semantic_canvas_diff(repo, &path, &old_tree, &new_tree)
        } else {
            None
        };
        output.push(FileDiff { path, textual, canvas });
    }
    Ok(DiffResult { files: output })
}

fn semantic_canvas_diff(repo: &Repository, path: &ProjectPath, old_tree: &Tree<'_>, new_tree: &Tree<'_>) -> Option<crate::modules::canvas::CanvasDiff> {
    let folder = path.to_canvas_folder()?;
    let old_meta = read_canvas(repo, old_tree, path, folder.clone())?;
    let new_meta = read_canvas(repo, new_tree, path, folder)?;
    Some(diff_canvases(&old_meta, &new_meta))
}

fn read_canvas(repo: &Repository, tree: &Tree<'_>, path: &ProjectPath, folder: ProjectPath) -> Option<CanvasMeta> {
    let entry = tree.get_path(path.as_path()).ok()?;
    let blob = repo.find_blob(entry.id()).ok()?;
    CanvasMeta::from_json(blob.content(), folder).ok()
}
