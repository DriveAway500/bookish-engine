use std::path::PathBuf;

use super::{current, AppState, CmdResult};
use crate::modules::error::MosaicError;
use crate::modules::git::{
    Author, BlameLine, CommitId, CommitInfo, CompareRequest, Comparison, DiffResult,
    FileComparison, GitAuth, GitRefs, GitStatus, LineRange, PullReport, PushReport, ResolvedRef,
};
use crate::modules::ipc::dto::file_arg;

/// Working-tree status.
#[tauri::command]
pub async fn git_status(state: AppState<'_>) -> CmdResult<GitStatus> {
    current(&state).await?.status().await
}

/// Flushes pending edits and commits everything.
#[tauri::command]
pub async fn git_commit(
    state: AppState<'_>,
    message: String,
    author_name: String,
    author_email: String,
) -> CmdResult<CommitInfo> {
    let author = Author {
        name: author_name,
        email: author_email,
    };
    current(&state).await?.commit(&message, &author).await
}

/// Paginated history.
#[tauri::command]
pub async fn git_log(
    state: AppState<'_>,
    limit: usize,
    offset: usize,
) -> CmdResult<Vec<CommitInfo>> {
    current(&state).await?.log(limit, offset).await
}

/// Diff between two commits, with semantic canvas diffs.
#[tauri::command]
pub async fn git_diff(state: AppState<'_>, from: String, to: String) -> CmdResult<DiffResult> {
    current(&state)
        .await?
        .diff(&CommitId(from), &CommitId(to))
        .await
}

/// Branches, tags and the state of HEAD.
#[tauri::command]
pub async fn git_refs(state: AppState<'_>) -> CmdResult<GitRefs> {
    current(&state).await?.git_refs().await
}

/// Resolves a revision or one of the `@empty`, `@index`, `@workdir` tokens.
#[tauri::command]
pub async fn git_resolve_ref(state: AppState<'_>, spec: String) -> CmdResult<ResolvedRef> {
    current(&state).await?.resolve_ref(&spec).await
}

/// Changes between two snapshots: commits, the empty tree, the index or the working tree.
#[tauri::command]
pub async fn git_compare(state: AppState<'_>, request: CompareRequest) -> CmdResult<Comparison> {
    current(&state).await?.compare(&request).await
}

/// One file of a comparison, with its patch text.
#[tauri::command]
pub async fn git_compare_file(
    state: AppState<'_>,
    request: CompareRequest,
    path: String,
) -> CmdResult<FileComparison> {
    current(&state)
        .await?
        .compare_file(&request, &file_arg(&path)?)
        .await
}

/// Commits that touched a file.
#[tauri::command]
pub async fn git_file_history(state: AppState<'_>, path: String) -> CmdResult<Vec<CommitInfo>> {
    current(&state).await?.file_history(&file_arg(&path)?).await
}

/// Content of a file as stored in a commit (read-only, no checkout).
#[tauri::command]
pub async fn git_file_at(state: AppState<'_>, commit: String, path: String) -> CmdResult<String> {
    current(&state)
        .await?
        .file_at(&CommitId(commit), &file_arg(&path)?)
        .await
}

/// Line authorship at HEAD.
#[tauri::command]
pub async fn git_blame(
    state: AppState<'_>,
    path: String,
    start: Option<usize>,
    end: Option<usize>,
) -> CmdResult<Vec<BlameLine>> {
    let range = match (start, end) {
        (Some(start), Some(end)) => Some(LineRange { start, end }),
        _ => None,
    };
    current(&state).await?.blame(&file_arg(&path)?, range).await
}

/// Exports a commit into a sibling folder and returns its path.
#[tauri::command]
pub async fn git_checkout_parallel(state: AppState<'_>, commit: String) -> CmdResult<String> {
    let dest = current(&state)
        .await?
        .checkout_parallel(&CommitId(commit))
        .await?;
    Ok(dest.to_string_lossy().into_owned())
}

/// Restores the working tree to a commit (after a safety snapshot).
#[tauri::command]
pub async fn git_restore(state: AppState<'_>, commit: String) -> CmdResult<()> {
    current(&state).await?.restore(&CommitId(commit)).await
}

/// Configured remotes and the effective MosaicPlus default.
#[tauri::command]
pub async fn git_remote_config(
    state: AppState<'_>,
) -> CmdResult<crate::modules::git::GitRemoteConfig> {
    current(&state).await?.remote_config().await
}

/// Adds a repository remote.
#[tauri::command]
pub async fn git_remote_add(state: AppState<'_>, name: String, url: String) -> CmdResult<()> {
    current(&state).await?.add_remote(&name, &url).await
}

/// Updates a repository remote URL.
#[tauri::command]
pub async fn git_remote_set_url(state: AppState<'_>, name: String, url: String) -> CmdResult<()> {
    current(&state).await?.set_remote_url(&name, &url).await
}

/// Removes a repository remote.
#[tauri::command]
pub async fn git_remote_remove(state: AppState<'_>, name: String) -> CmdResult<()> {
    current(&state).await?.remove_remote(&name).await
}

/// Sets the repository's MosaicPlus default remote.
#[tauri::command]
pub async fn git_remote_set_default(state: AppState<'_>, name: String) -> CmdResult<()> {
    current(&state).await?.set_default_remote(&name).await
}

/// Clones a repository (no open project needed).
#[tauri::command]
pub async fn git_clone(state: AppState<'_>, url: String, dest: String) -> CmdResult<()> {
    let git = state.new_git();
    let dest = PathBuf::from(dest);
    tokio::task::spawn_blocking(move || git.clone_repo(&url, &dest, GitAuth::None))
        .await
        .map_err(|e| MosaicError::internal(format!("task failed: {e}")))?
}

/// Pushes the current branch.
#[tauri::command]
pub async fn git_push(state: AppState<'_>) -> CmdResult<PushReport> {
    current(&state).await?.push().await
}

/// Pulls and integrates the remote branch.
#[tauri::command]
pub async fn git_pull(state: AppState<'_>) -> CmdResult<PullReport> {
    current(&state).await?.pull().await
}
