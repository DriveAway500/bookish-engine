//! Comparison of two snapshots of the repository: a commit, the empty tree, the index or the
//! working tree. It feeds the Git Tree page: one entry per changed path with its primary status,
//! the staged and unstaged parts, rename information, line counts and object details.
//!
//! The functions are blocking and operate on an already opened [`Repository`].

use git2::{
    BranchType, Commit, Delta, Diff, DiffDelta, DiffFile, DiffFindOptions, DiffFlags, DiffOptions,
    FileMode, ObjectType, Oid, Patch, Repository, Tree, TreeWalkMode, TreeWalkResult,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::diff::canvas_diff;
use crate::modules::canvas::CanvasDiff;
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::{layout, ProjectPath};

/// Reference token for the empty tree (what a repository without commits compares against).
pub const EMPTY_TREE: &str = "@empty";
/// Reference token for the index (staging area).
pub const INDEX: &str = "@index";
/// Reference token for the working tree.
pub const WORKING_TREE: &str = "@workdir";

const MAX_REFS: usize = 500;

fn err(op: &'static str) -> impl Fn(git2::Error) -> MosaicError {
    move |e| MosaicError::git(op, e.message())
}

// ---- wire types ---------------------------------------------------------------------------

/// What to compare.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CompareRequest {
    /// Base reference: a revision (`HEAD`, branch, tag, id, `HEAD~1`) or one of the tokens
    /// [`EMPTY_TREE`], [`INDEX`], [`WORKING_TREE`].
    pub base: String,
    /// Target reference, same syntax as `base`.
    pub target: String,
    /// `true` compares from the merge base of both sides (`base...target`) instead of directly.
    pub merge_base: bool,
    /// Also report ignored files (only meaningful when the target is the working tree).
    pub include_ignored: bool,
}

/// What a reference resolved to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RefKind {
    /// A commit.
    Commit,
    /// The empty tree.
    EmptyTree,
    /// The index.
    Index,
    /// The working tree.
    WorkingTree,
}

/// A resolved reference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResolvedRef {
    /// The text that was resolved.
    pub spec: String,
    /// What it is.
    pub kind: RefKind,
    /// Full commit id (commits only).
    pub id: Option<String>,
    /// Abbreviated commit id.
    pub short_id: Option<String>,
    /// First line of the commit message.
    pub summary: Option<String>,
    /// Commit time in Unix seconds.
    pub timestamp: Option<i64>,
    /// Parent commit ids (two or more for a merge).
    pub parents: Vec<String>,
}

/// Primary status of a path in a comparison, or the kind of change in one area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeStatus {
    /// `A`
    Added,
    /// `M`
    Modified,
    /// `D`
    Deleted,
    /// `R`
    Renamed,
    /// `T`
    TypeChanged,
    /// `?`
    Untracked,
    /// `!`
    Conflicted,
    /// Ignored by `.gitignore`.
    Ignored,
    /// Staged and unstaged changes cancel out: nothing differs between Base and Target.
    NoNetChange,
}

/// What a tree entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectKind {
    /// Regular file (executable or not).
    File,
    /// Symbolic link.
    Symlink,
    /// Submodule (gitlink).
    Submodule,
}

/// One changed path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TreeChange {
    /// Path in the target (the old path for a deletion).
    pub path: ProjectPath,
    /// Path in the base, for renames.
    pub old_path: Option<ProjectPath>,
    /// Primary status in this comparison.
    pub status: ChangeStatus,
    /// Rename similarity in percent. Approximate: libgit2 does not expose its own score.
    pub similarity: Option<u8>,
    /// Change between HEAD and the index. `None` when staged/unstaged do not apply.
    pub staged: Option<ChangeStatus>,
    /// Change between the index and the working tree. `None` when not applicable.
    pub unstaged: Option<ChangeStatus>,
    /// Kind of the entry in the base.
    pub old_kind: Option<ObjectKind>,
    /// Kind of the entry in the target.
    pub new_kind: Option<ObjectKind>,
    /// Binary content: there is no text diff.
    pub binary: bool,
    /// The file mode (executable bit) differs between both sides.
    pub mode_changed: bool,
    /// Git file mode in the base.
    pub old_mode: Option<u32>,
    /// Git file mode in the target.
    pub new_mode: Option<u32>,
    /// Added lines (`None` for binary content and entries without text).
    pub additions: Option<u32>,
    /// Removed lines.
    pub deletions: Option<u32>,
    /// Object id in the base.
    pub old_id: Option<String>,
    /// Object id in the target (computed from the file for the working tree).
    pub new_id: Option<String>,
    /// Size in bytes in the base.
    pub old_size: Option<u64>,
    /// Size in bytes in the target.
    pub new_size: Option<u64>,
    /// Link target in the base, for symlinks.
    pub old_target: Option<String>,
    /// Link target in the target, for symlinks.
    pub new_target: Option<String>,
    /// Changes whenever the content of either side changes; "viewed" marks are keyed on it.
    pub fingerprint: String,
}

/// An unchanged path of the target snapshot (so the whole tree can be drawn).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SnapshotEntry {
    /// Path.
    pub path: ProjectPath,
    /// Kind.
    pub kind: ObjectKind,
}

/// Totals of a comparison.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CompareSummary {
    /// Changed files (every status except no-net-change and ignored).
    pub files: usize,
    /// Added lines.
    pub additions: usize,
    /// Removed lines.
    pub deletions: usize,
    /// Files with status `A`.
    pub added: usize,
    /// Files with status `M`.
    pub modified: usize,
    /// Files with status `D`.
    pub deleted: usize,
    /// Files with status `R`.
    pub renamed: usize,
    /// Files with status `T`.
    pub type_changed: usize,
    /// Files with status `?`.
    pub untracked: usize,
    /// Files with status `!`.
    pub conflicted: usize,
    /// Ignored files (not part of `files`).
    pub ignored: usize,
    /// Staged-then-reverted files (not part of `files`).
    pub no_net_change: usize,
}

/// Result of [`compare`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Comparison {
    /// The requested base.
    pub base: ResolvedRef,
    /// The requested target.
    pub target: ResolvedRef,
    /// The base actually used: the merge base when `merge_base` was requested.
    pub effective_base: ResolvedRef,
    /// Whether `effective_base` is a merge base.
    pub used_merge_base: bool,
    /// Whether staged/unstaged indicators apply to this comparison.
    pub staged_applicable: bool,
    /// Changed paths.
    pub entries: Vec<TreeChange>,
    /// Paths of the target snapshot (changed ones included).
    pub snapshot: Vec<SnapshotEntry>,
    /// Totals.
    pub summary: CompareSummary,
}

/// One file of a comparison with its text patch.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileComparison {
    /// The entry, with the same data as in [`Comparison::entries`].
    pub change: TreeChange,
    /// Unified patch, or a note for binary content.
    pub textual: String,
    /// Semantic canvas diff for canvas metadata files (commit to commit comparisons).
    pub canvas: Option<CanvasDiff>,
    /// The resolved base.
    pub base: ResolvedRef,
    /// The resolved target.
    pub target: ResolvedRef,
}

/// A branch or a tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RefInfo {
    /// Short display name.
    pub name: String,
    /// Full reference name, usable as a revision.
    pub spec: String,
    /// Commit id.
    pub id: String,
    /// Abbreviated commit id.
    pub short_id: String,
    /// First line of the commit message.
    pub summary: String,
    /// Commit time in Unix seconds.
    pub timestamp: i64,
}

/// State of HEAD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HeadInfo {
    /// Current branch (`None` when detached or unborn without a name).
    pub branch: Option<String>,
    /// HEAD points at a commit instead of a branch.
    pub detached: bool,
    /// The repository has no commits yet.
    pub unborn: bool,
    /// Commit id of HEAD.
    pub id: Option<String>,
}

/// Everything a reference selector can offer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GitRefs {
    /// HEAD.
    pub head: HeadInfo,
    /// Local branches.
    pub branches: Vec<RefInfo>,
    /// Remote-tracking branches.
    pub remote_branches: Vec<RefInfo>,
    /// Tags that point at commits.
    pub tags: Vec<RefInfo>,
}

// ---- references ---------------------------------------------------------------------------

enum Side<'r> {
    Empty,
    Index,
    Work,
    Tree(Commit<'r>),
}

impl<'r> Side<'r> {
    fn tree(&self) -> MosaicResult<Option<Tree<'r>>> {
        match self {
            Side::Tree(c) => c.tree().map(Some).map_err(err("compare")),
            _ => Ok(None),
        }
    }

    fn is_snapshot_of_commits(&self) -> bool {
        matches!(self, Side::Tree(_) | Side::Empty)
    }
}

fn head_commit(repo: &Repository) -> Option<Commit<'_>> {
    repo.head().ok().and_then(|h| h.peel_to_commit().ok())
}

fn commit_ref(spec: &str, c: &Commit<'_>) -> ResolvedRef {
    let id = c.id().to_string();
    ResolvedRef {
        spec: spec.to_string(),
        kind: RefKind::Commit,
        short_id: Some(id.chars().take(7).collect()),
        id: Some(id),
        summary: Some(c.summary().unwrap_or("").to_string()),
        timestamp: Some(c.time().seconds()),
        parents: c.parent_ids().map(|p| p.to_string()).collect(),
    }
}

fn token_ref(spec: &str, kind: RefKind) -> ResolvedRef {
    ResolvedRef {
        spec: spec.to_string(),
        kind,
        id: None,
        short_id: None,
        summary: None,
        timestamp: None,
        parents: Vec::new(),
    }
}

fn resolve<'r>(repo: &'r Repository, spec: &str) -> MosaicResult<(Side<'r>, ResolvedRef)> {
    match spec {
        EMPTY_TREE => return Ok((Side::Empty, token_ref(spec, RefKind::EmptyTree))),
        INDEX => return Ok((Side::Index, token_ref(spec, RefKind::Index))),
        WORKING_TREE => return Ok((Side::Work, token_ref(spec, RefKind::WorkingTree))),
        _ => {}
    }
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err(MosaicError::git("resolve_ref", "the reference is empty"));
    }
    if trimmed == "HEAD" && head_commit(repo).is_none() {
        return Err(MosaicError::git(
            "resolve_ref",
            "HEAD does not exist yet: the repository has no commits",
        ));
    }
    let object = repo.revparse_single(trimmed).map_err(|_| {
        MosaicError::git(
            "resolve_ref",
            format!("{trimmed:?} is not a known reference"),
        )
    })?;
    let commit = object.peel_to_commit().map_err(|_| {
        MosaicError::git(
            "resolve_ref",
            format!("{trimmed:?} does not point to a commit"),
        )
    })?;
    let info = commit_ref(trimmed, &commit);
    Ok((Side::Tree(commit), info))
}

/// Resolves one reference (used to validate a selector as the user types).
pub fn resolve_ref(repo: &Repository, spec: &str) -> MosaicResult<ResolvedRef> {
    resolve(repo, spec).map(|(_, info)| info)
}

fn ref_info(name: &str, spec: &str, commit: &Commit<'_>) -> RefInfo {
    let id = commit.id().to_string();
    RefInfo {
        name: name.to_string(),
        spec: spec.to_string(),
        short_id: id.chars().take(7).collect(),
        id,
        summary: commit.summary().unwrap_or("").to_string(),
        timestamp: commit.time().seconds(),
    }
}

/// Branches, tags and the state of HEAD.
pub fn refs(repo: &Repository) -> MosaicResult<GitRefs> {
    let head_ref = repo.head().ok();
    let head_id = head_commit(repo).map(|c| c.id().to_string());
    let unborn = head_id.is_none();
    let detached = repo.head_detached().unwrap_or(false);
    let branch = match &head_ref {
        Some(h) if h.is_branch() => h.shorthand().map(str::to_owned),
        _ => repo
            .find_reference("HEAD")
            .ok()
            .and_then(|r| r.symbolic_target().map(str::to_owned))
            .and_then(|t| t.strip_prefix("refs/heads/").map(str::to_owned)),
    };

    let collect = |kind: BranchType| -> MosaicResult<Vec<RefInfo>> {
        let mut out = Vec::new();
        for item in repo.branches(Some(kind)).map_err(err("refs"))? {
            let (branch, _) = item.map_err(err("refs"))?;
            let name = match branch.name() {
                Ok(Some(n)) => n.to_string(),
                _ => continue,
            };
            if name.ends_with("/HEAD") {
                continue;
            }
            let Ok(commit) = branch.get().peel_to_commit() else {
                continue;
            };
            let spec = branch.get().name().unwrap_or(&name).to_string();
            out.push(ref_info(&name, &spec, &commit));
            if out.len() >= MAX_REFS {
                break;
            }
        }
        out.sort_by(|a, b| {
            b.timestamp
                .cmp(&a.timestamp)
                .then_with(|| a.name.cmp(&b.name))
        });
        Ok(out)
    };

    let mut tags = Vec::new();
    for name in repo.tag_names(None).map_err(err("refs"))?.iter().flatten() {
        let spec = format!("refs/tags/{name}");
        let Ok(object) = repo.revparse_single(&spec) else {
            continue;
        };
        let Ok(commit) = object.peel_to_commit() else {
            continue;
        };
        tags.push(ref_info(name, &spec, &commit));
        if tags.len() >= MAX_REFS {
            break;
        }
    }
    tags.sort_by(|a, b| {
        b.timestamp
            .cmp(&a.timestamp)
            .then_with(|| a.name.cmp(&b.name))
    });

    Ok(GitRefs {
        head: HeadInfo {
            branch,
            detached: detached && !unborn,
            unborn,
            id: head_id,
        },
        branches: collect(BranchType::Local)?,
        remote_branches: collect(BranchType::Remote)?,
        tags,
    })
}

// ---- diff construction --------------------------------------------------------------------

fn diff_options(include_untracked: bool, include_ignored: bool) -> DiffOptions {
    let mut opts = DiffOptions::new();
    opts.include_typechange(true)
        .include_untracked(include_untracked)
        .recurse_untracked_dirs(include_untracked)
        .show_untracked_content(include_untracked)
        .include_ignored(include_ignored)
        .recurse_ignored_dirs(false);
    opts
}

fn make_diff<'r>(
    repo: &'r Repository,
    base: &Side<'r>,
    target: &Side<'r>,
    mut opts: DiffOptions,
) -> MosaicResult<Diff<'r>> {
    let op = err("compare");
    let diff = match (base, target) {
        (Side::Empty | Side::Tree(_), Side::Empty | Side::Tree(_)) => {
            let (a, b) = (base.tree()?, target.tree()?);
            repo.diff_tree_to_tree(a.as_ref(), b.as_ref(), Some(&mut opts))
        }
        (Side::Empty | Side::Tree(_), Side::Index) => {
            let a = base.tree()?;
            repo.diff_tree_to_index(a.as_ref(), None, Some(&mut opts))
        }
        (Side::Empty | Side::Tree(_), Side::Work) => {
            let a = base.tree()?;
            repo.diff_tree_to_workdir_with_index(a.as_ref(), Some(&mut opts))
        }
        (Side::Index, Side::Work) => repo.diff_index_to_workdir(None, Some(&mut opts)),
        // The mirrored comparisons are computed forwards and reversed.
        (Side::Index, Side::Empty | Side::Tree(_)) => {
            opts.reverse(true);
            let b = target.tree()?;
            repo.diff_tree_to_index(b.as_ref(), None, Some(&mut opts))
        }
        (Side::Work, Side::Empty | Side::Tree(_)) => {
            opts.reverse(true);
            let b = target.tree()?;
            repo.diff_tree_to_workdir_with_index(b.as_ref(), Some(&mut opts))
        }
        (Side::Work, Side::Index) => {
            opts.reverse(true);
            repo.diff_index_to_workdir(None, Some(&mut opts))
        }
        (Side::Index, Side::Index) | (Side::Work, Side::Work) => {
            repo.diff_tree_to_tree(None, None, Some(&mut opts))
        }
    };
    let mut diff = diff.map_err(op)?;
    let mut find = DiffFindOptions::new();
    find.renames(true).for_untracked(true);
    diff.find_similar(Some(&mut find)).map_err(err("compare"))?;
    Ok(diff)
}

// ---- per-delta details --------------------------------------------------------------------

fn status_of(delta: Delta) -> Option<ChangeStatus> {
    Some(match delta {
        Delta::Unmodified => return None,
        Delta::Added | Delta::Copied => ChangeStatus::Added,
        Delta::Deleted => ChangeStatus::Deleted,
        Delta::Modified | Delta::Unreadable => ChangeStatus::Modified,
        Delta::Renamed => ChangeStatus::Renamed,
        Delta::Typechange => ChangeStatus::TypeChanged,
        Delta::Untracked => ChangeStatus::Untracked,
        Delta::Ignored => ChangeStatus::Ignored,
        Delta::Conflicted => ChangeStatus::Conflicted,
    })
}

fn kind_of(repo: &Repository, file: &DiffFile<'_>) -> Option<ObjectKind> {
    if !file.exists() {
        return None;
    }
    // Working-tree files carry no object id: ask the file system, which knows about links.
    if !file.is_valid_id() || file.id().is_zero() {
        let on_disk = repo.workdir().zip(file.path()).map(|(w, p)| w.join(p));
        if on_disk
            .and_then(|p| std::fs::symlink_metadata(p).ok())
            .is_some_and(|m| m.file_type().is_symlink())
        {
            return Some(ObjectKind::Symlink);
        }
    }
    match file.mode() {
        FileMode::Link => Some(ObjectKind::Symlink),
        FileMode::Commit => Some(ObjectKind::Submodule),
        FileMode::Tree | FileMode::Unreadable => None,
        _ => Some(ObjectKind::File),
    }
}

fn mode_of(file: &DiffFile<'_>) -> Option<u32> {
    file.exists().then(|| i32::from(file.mode()) as u32)
}

fn file_path(file: &DiffFile<'_>) -> Option<ProjectPath> {
    file.path().and_then(|p| ProjectPath::new(p).ok())
}

fn valid_id(file: &DiffFile<'_>) -> Option<Oid> {
    (file.exists() && file.is_valid_id() && !file.id().is_zero()).then(|| file.id())
}

/// Content of one side: the blob when it has an id, otherwise the file in the working tree.
fn side_bytes(repo: &Repository, file: &DiffFile<'_>, kind: Option<ObjectKind>) -> Option<Vec<u8>> {
    if kind == Some(ObjectKind::Submodule) {
        return None;
    }
    if let Some(blob) = valid_id(file).and_then(|id| repo.find_blob(id).ok()) {
        return Some(blob.content().to_vec());
    }
    // Not in the object database (working tree, or a hash libgit2 computed): read the disk.
    let rel = file.path()?;
    let abs = repo.workdir()?.join(rel);
    if kind == Some(ObjectKind::Symlink) {
        return std::fs::read_link(&abs)
            .ok()
            .map(|t| t.to_string_lossy().into_owned().into_bytes());
    }
    std::fs::read(abs).ok()
}

fn side_id(repo: &Repository, file: &DiffFile<'_>, kind: Option<ObjectKind>) -> Option<String> {
    if let Some(id) = valid_id(file) {
        return Some(id.to_string());
    }
    if !file.exists() || kind == Some(ObjectKind::Submodule) {
        return None;
    }
    // Working-tree side: hash what is on disk so the fingerprint follows the content.
    let rel = file.path()?;
    let abs = repo.workdir()?.join(rel);
    if kind == Some(ObjectKind::Symlink) {
        let target = std::fs::read_link(&abs).ok()?;
        return Oid::hash_object(ObjectType::Blob, target.to_string_lossy().as_bytes())
            .ok()
            .map(|o| o.to_string());
    }
    Oid::hash_file(ObjectType::Blob, abs)
        .ok()
        .map(|o| o.to_string())
}

fn side_size(repo: &Repository, file: &DiffFile<'_>) -> Option<u64> {
    if !file.exists() {
        return None;
    }
    if file.size() > 0 {
        return Some(file.size());
    }
    if let Some(id) = valid_id(file) {
        return repo.find_blob(id).ok().map(|b| b.size() as u64);
    }
    let abs = repo.workdir()?.join(file.path()?);
    std::fs::symlink_metadata(abs).ok().map(|m| m.len())
}

/// Share of identical content between two versions of a file, 0–100. Lines are weighted by their
/// length. Approximate: the score libgit2 used to pair the rename is not exposed by `git2`.
fn similarity_percent(old: &[u8], new: &[u8]) -> u8 {
    if old == new {
        return 100;
    }
    if old.contains(&0) || new.contains(&0) {
        return 0;
    }
    fn count(bytes: &[u8]) -> (HashMap<&[u8], (usize, usize)>, usize) {
        let mut map: HashMap<&[u8], (usize, usize)> = HashMap::new();
        let mut total = 0;
        for line in bytes.split(|b| *b == b'\n') {
            let entry = map.entry(line).or_insert((0, line.len() + 1));
            entry.0 += 1;
            total += line.len() + 1;
        }
        (map, total)
    }
    let (a, total_a) = count(old);
    let (b, total_b) = count(new);
    let common: usize = a
        .iter()
        .map(|(line, (n, weight))| b.get(line).map_or(0, |(m, _)| (*n).min(*m) * weight))
        .sum();
    let denominator = total_a.max(total_b).max(1);
    ((common * 100) / denominator).min(100) as u8
}

struct Detail {
    change: TreeChange,
    textual: String,
}

fn describe(
    repo: &Repository,
    diff: &Diff<'_>,
    idx: usize,
    delta: &DiffDelta<'_>,
    status: ChangeStatus,
    want_patch: bool,
) -> Option<Detail> {
    let (old, new) = (delta.old_file(), delta.new_file());
    let shown = if status == ChangeStatus::Deleted {
        file_path(&old)
    } else {
        file_path(&new)
    }
    .or_else(|| file_path(&old))?;
    let renamed = status == ChangeStatus::Renamed;
    let old_path = renamed.then(|| file_path(&old)).flatten();

    let (old_kind, new_kind) = (kind_of(repo, &old), kind_of(repo, &new));
    let old_mode = mode_of(&old);
    let new_mode = mode_of(&new);
    let mode_changed = old_kind == Some(ObjectKind::File)
        && new_kind == Some(ObjectKind::File)
        && old_mode != new_mode;

    let old_id = side_id(repo, &old, old_kind);
    let new_id = side_id(repo, &new, new_kind);

    let mut binary = delta.flags().contains(DiffFlags::BINARY);
    let mut additions = None;
    let mut deletions = None;
    let mut textual = String::new();
    if let Ok(Some(mut patch)) = Patch::from_diff(diff, idx) {
        binary = binary || patch.delta().flags().contains(DiffFlags::BINARY);
        if binary {
            if want_patch {
                textual = "Binary files differ".to_string();
            }
        } else {
            if let Ok((_, a, d)) = patch.line_stats() {
                additions = Some(a as u32);
                deletions = Some(d as u32);
            }
            if want_patch {
                textual = patch
                    .to_buf()
                    .ok()
                    .and_then(|b| b.as_str().map(str::to_owned))
                    .unwrap_or_else(|| "Binary files differ".to_string());
            }
        }
    }

    let similarity = if renamed {
        match (
            side_bytes(repo, &old, old_kind),
            side_bytes(repo, &new, new_kind),
        ) {
            (Some(a), Some(b)) => Some(similarity_percent(&a, &b)),
            _ => None,
        }
    } else {
        None
    };

    let link_target = |file: &DiffFile<'_>, kind: Option<ObjectKind>| {
        (kind == Some(ObjectKind::Symlink))
            .then(|| side_bytes(repo, file, kind))
            .flatten()
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    };

    let fingerprint = format!(
        "{}:{}:{}:{}",
        old_id.as_deref().unwrap_or("-"),
        new_id.as_deref().unwrap_or("-"),
        old_mode.unwrap_or(0),
        new_mode.unwrap_or(0)
    );
    Some(Detail {
        change: TreeChange {
            path: shown,
            old_path,
            status,
            similarity,
            staged: None,
            unstaged: None,
            old_kind,
            new_kind,
            binary,
            mode_changed,
            old_mode,
            new_mode,
            additions,
            deletions,
            // A submodule is a directory on disk: its size says nothing about the entry.
            old_size: (old_kind != Some(ObjectKind::Submodule))
                .then(|| side_size(repo, &old))
                .flatten(),
            new_size: (new_kind != Some(ObjectKind::Submodule))
                .then(|| side_size(repo, &new))
                .flatten(),
            old_target: link_target(&old, old_kind),
            new_target: link_target(&new, new_kind),
            old_id,
            new_id,
            fingerprint,
        },
        textual,
    })
}

/// Statuses per path of one area diff (new path for renames).
fn area_statuses(
    repo: &Repository,
    base: &Side<'_>,
    target: &Side<'_>,
    include_untracked: bool,
) -> MosaicResult<BTreeMap<String, (ChangeStatus, usize)>> {
    // The map value keeps the delta position so the caller can build details when needed.
    let diff = make_diff(repo, base, target, diff_options(include_untracked, false))?;
    let mut out = BTreeMap::new();
    for idx in 0..diff.deltas().len() {
        let Some(delta) = diff.get_delta(idx) else {
            continue;
        };
        let Some(status) = status_of(delta.status()) else {
            continue;
        };
        let file = if status == ChangeStatus::Deleted {
            delta.old_file()
        } else {
            delta.new_file()
        };
        if let Some(path) = file_path(&file) {
            out.insert(path.to_string(), (status, idx));
        }
    }
    Ok(out)
}

// ---- the comparison -----------------------------------------------------------------------

struct Run<'r> {
    base_info: ResolvedRef,
    target_info: ResolvedRef,
    effective_info: ResolvedRef,
    used_merge_base: bool,
    base: Side<'r>,
    target: Side<'r>,
    include_ignored: bool,
}

fn prepare<'r>(repo: &'r Repository, req: &CompareRequest) -> MosaicResult<Run<'r>> {
    let side = |spec: &str, role: &str| {
        resolve(repo, spec).map_err(|e| match e {
            MosaicError::Git { message, .. } => {
                MosaicError::git("compare", format!("{role} reference: {message}"))
            }
            other => other,
        })
    };
    let (base, base_info) = side(&req.base, "base")?;
    let (target, target_info) = side(&req.target, "target")?;
    if !req.merge_base {
        return Ok(Run {
            effective_info: base_info.clone(),
            base_info,
            target_info,
            used_merge_base: false,
            base,
            target,
            include_ignored: req.include_ignored,
        });
    }
    // `A...B`: from the merge base of A and B (HEAD stands in for a side that is not a commit).
    let head = head_commit(repo);
    let commit_of = |side: &Side<'r>| -> Option<Oid> {
        match side {
            Side::Tree(c) => Some(c.id()),
            Side::Index | Side::Work => head.as_ref().map(Commit::id),
            Side::Empty => None,
        }
    };
    let (Some(a), Some(b)) = (commit_of(&base), commit_of(&target)) else {
        return Err(MosaicError::git(
            "compare",
            "a merge base needs commits on both sides",
        ));
    };
    let mb = repo
        .merge_base(a, b)
        .map_err(|_| MosaicError::git("compare", "the two references share no common ancestor"))?;
    let commit = repo.find_commit(mb).map_err(err("compare"))?;
    let effective_info = commit_ref(
        &format!("merge-base({}, {})", req.base, req.target),
        &commit,
    );
    Ok(Run {
        base_info,
        target_info,
        effective_info,
        used_merge_base: true,
        base: Side::Tree(commit),
        target,
        include_ignored: req.include_ignored,
    })
}

fn is_head_equivalent(repo: &Repository, side: &Side<'_>) -> bool {
    let head = head_commit(repo);
    match side {
        Side::Empty => head.is_none(),
        Side::Tree(c) => head.is_some_and(|h| h.id() == c.id()),
        _ => false,
    }
}

fn conflicted_paths(repo: &Repository) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Ok(index) = repo.index() else {
        return out;
    };
    if !index.has_conflicts() {
        return out;
    }
    if let Ok(conflicts) = index.conflicts() {
        for c in conflicts.flatten() {
            let entry = c.our.or(c.their).or(c.ancestor);
            if let Some(e) = entry {
                out.insert(String::from_utf8_lossy(&e.path).into_owned());
            }
        }
    }
    out
}

fn summarize(entries: &[TreeChange]) -> CompareSummary {
    let mut s = CompareSummary::default();
    for e in entries {
        match e.status {
            ChangeStatus::Ignored => {
                s.ignored += 1;
                continue;
            }
            ChangeStatus::NoNetChange => {
                s.no_net_change += 1;
                continue;
            }
            ChangeStatus::Added => s.added += 1,
            ChangeStatus::Modified => s.modified += 1,
            ChangeStatus::Deleted => s.deleted += 1,
            ChangeStatus::Renamed => s.renamed += 1,
            ChangeStatus::TypeChanged => s.type_changed += 1,
            ChangeStatus::Untracked => s.untracked += 1,
            ChangeStatus::Conflicted => s.conflicted += 1,
        }
        s.files += 1;
        s.additions += e.additions.unwrap_or(0) as usize;
        s.deletions += e.deletions.unwrap_or(0) as usize;
    }
    s
}

fn snapshot(repo: &Repository, target: &Side<'_>) -> MosaicResult<Vec<SnapshotEntry>> {
    let mut out = Vec::new();
    let mut push = |path: &str, kind: ObjectKind| {
        if let Ok(path) = ProjectPath::new(path) {
            out.push(SnapshotEntry { path, kind });
        }
    };
    match target {
        Side::Empty => {}
        Side::Tree(commit) => {
            let tree = commit.tree().map_err(err("compare"))?;
            tree.walk(TreeWalkMode::PreOrder, |dir, entry| {
                let kind = match entry.kind() {
                    Some(ObjectType::Blob) if entry.filemode() == 0o120000 => ObjectKind::Symlink,
                    Some(ObjectType::Blob) => ObjectKind::File,
                    Some(ObjectType::Commit) => ObjectKind::Submodule,
                    _ => return TreeWalkResult::Ok,
                };
                if let Some(name) = entry.name() {
                    push(&format!("{dir}{name}"), kind);
                }
                TreeWalkResult::Ok
            })
            .map_err(err("compare"))?;
        }
        Side::Index | Side::Work => {
            let index = repo.index().map_err(err("compare"))?;
            for entry in index.iter() {
                if (entry.flags >> 12) & 0x3 != 0 {
                    continue; // conflict stages are reported as conflicted entries
                }
                let path = String::from_utf8_lossy(&entry.path).into_owned();
                if matches!(target, Side::Work) {
                    // A tracked file removed from the disk is a change, not part of the snapshot.
                    let abs = repo.workdir().map(|w| w.join(&path));
                    if abs.is_none_or(|a| std::fs::symlink_metadata(a).is_err()) {
                        continue;
                    }
                }
                let kind = match entry.mode & 0o170000 {
                    0o120000 => ObjectKind::Symlink,
                    0o160000 => ObjectKind::Submodule,
                    _ => ObjectKind::File,
                };
                push(&path, kind);
            }
        }
    }
    Ok(out)
}

/// The full set of changes between `req.base` and `req.target`.
pub fn compare(repo: &Repository, req: &CompareRequest) -> MosaicResult<Comparison> {
    let run = prepare(repo, req)?;
    let (entries, staged_applicable) = collect(repo, &run, None)?;
    let entries: Vec<TreeChange> = entries.into_iter().map(|d| d.change).collect();
    let summary = summarize(&entries);
    Ok(Comparison {
        snapshot: snapshot(repo, &run.target)?,
        base: run.base_info,
        target: run.target_info,
        effective_base: run.effective_info,
        used_merge_base: run.used_merge_base,
        staged_applicable,
        entries,
        summary,
    })
}

/// Builds every entry; with `only` set, only that path gets its patch text.
fn collect(
    repo: &Repository,
    run: &Run<'_>,
    only: Option<&str>,
) -> MosaicResult<(Vec<Detail>, bool)> {
    let touches_index = matches!(run.target, Side::Index | Side::Work)
        || matches!(run.base, Side::Index | Side::Work);
    let base_is_head = is_head_equivalent(repo, &run.base);
    let staged_applicable = base_is_head && matches!(run.target, Side::Index | Side::Work);
    let unstaged_applicable =
        matches!(run.target, Side::Work) && (base_is_head || matches!(run.base, Side::Index));
    let any_applicable = staged_applicable || unstaged_applicable;
    let includes_work = matches!(run.target, Side::Work) || matches!(run.base, Side::Work);

    let diff = make_diff(
        repo,
        &run.base,
        &run.target,
        diff_options(includes_work, run.include_ignored && includes_work),
    )?;

    let mut entries: BTreeMap<String, Detail> = BTreeMap::new();
    for idx in 0..diff.deltas().len() {
        let Some(delta) = diff.get_delta(idx) else {
            continue;
        };
        let Some(status) = status_of(delta.status()) else {
            continue;
        };
        // Only the requested file pays for its patch text.
        let wants_patch = only.is_some_and(|wanted| {
            [delta.new_file().path(), delta.old_file().path()]
                .into_iter()
                .flatten()
                .any(|p| p.to_string_lossy() == wanted)
        });
        if let Some(detail) = describe(repo, &diff, idx, &delta, status, wants_patch) {
            // libgit2 blends tree→index and index→working tree: a change that was staged and then
            // reverted on disk comes out "modified" with identical content on both ends.
            let c = &detail.change;
            let identical = c.status == ChangeStatus::Modified
                && c.old_id.is_some()
                && c.old_id == c.new_id
                && !c.mode_changed;
            if identical {
                continue;
            }
            entries.insert(detail.change.path.to_string(), detail);
        }
    }

    // Staged and unstaged parts.
    if any_applicable {
        let mut staged = BTreeMap::new();
        let mut unstaged = BTreeMap::new();
        let mut staged_diff = None;
        let mut unstaged_diff = None;
        if staged_applicable {
            staged = area_statuses(repo, &run.base, &Side::Index, false)?;
            staged_diff = Some(make_diff(
                repo,
                &run.base,
                &Side::Index,
                diff_options(false, false),
            )?);
        }
        if unstaged_applicable {
            unstaged = area_statuses(repo, &Side::Index, &Side::Work, true)?;
            unstaged_diff = Some(make_diff(
                repo,
                &Side::Index,
                &Side::Work,
                diff_options(true, false),
            )?);
        }
        for (path, (status, _)) in &staged {
            if let Some(e) = entries.get_mut(path) {
                e.change.staged = Some(*status);
            }
        }
        for (path, (status, _)) in &unstaged {
            if let Some(e) = entries.get_mut(path) {
                e.change.unstaged = Some(*status);
            }
        }
        // A path changed in an area but equal at both ends stays visible as "no net change".
        let mut extra: Vec<(String, &Diff<'_>, usize, ChangeStatus)> = Vec::new();
        if let Some(d) = &staged_diff {
            for (path, (status, idx)) in &staged {
                if !entries.contains_key(path) {
                    extra.push((path.clone(), d, *idx, *status));
                }
            }
        }
        if let Some(d) = &unstaged_diff {
            for (path, (status, idx)) in &unstaged {
                if !entries.contains_key(path) && !extra.iter().any(|(p, ..)| p == path) {
                    extra.push((path.clone(), d, *idx, *status));
                }
            }
        }
        for (path, d, idx, status) in extra {
            let Some(delta) = d.get_delta(idx) else {
                continue;
            };
            if let Some(mut detail) = describe(repo, d, idx, &delta, status, false) {
                detail.change.status = ChangeStatus::NoNetChange;
                detail.change.additions = None;
                detail.change.deletions = None;
                detail.change.staged = staged.get(&path).map(|(s, _)| *s);
                detail.change.unstaged = unstaged.get(&path).map(|(s, _)| *s);
                entries.insert(path, detail);
            }
        }
    }

    if touches_index {
        for path in conflicted_paths(repo) {
            if let Some(e) = entries.get_mut(&path) {
                e.change.status = ChangeStatus::Conflicted;
            } else if let Ok(project_path) = ProjectPath::new(&path) {
                entries.insert(
                    path.clone(),
                    Detail {
                        change: TreeChange {
                            path: project_path,
                            old_path: None,
                            status: ChangeStatus::Conflicted,
                            similarity: None,
                            staged: None,
                            unstaged: None,
                            old_kind: None,
                            new_kind: Some(ObjectKind::File),
                            binary: false,
                            mode_changed: false,
                            old_mode: None,
                            new_mode: None,
                            additions: None,
                            deletions: None,
                            old_id: None,
                            new_id: None,
                            old_size: None,
                            new_size: None,
                            old_target: None,
                            new_target: None,
                            fingerprint: format!("conflict:{path}"),
                        },
                        textual: String::new(),
                    },
                );
            }
        }
    }

    Ok((
        entries.into_values().collect(),
        staged_applicable || unstaged_applicable,
    ))
}

fn tree_or_empty<'r>(repo: &'r Repository, side: &Side<'r>) -> MosaicResult<Tree<'r>> {
    if let Some(tree) = side.tree()? {
        return Ok(tree);
    }
    let id = repo
        .treebuilder(None)
        .and_then(|b| b.write())
        .map_err(err("compare_file"))?;
    repo.find_tree(id).map_err(err("compare_file"))
}

/// One file of a comparison with its patch text.
pub fn compare_file(
    repo: &Repository,
    req: &CompareRequest,
    path: &str,
) -> MosaicResult<FileComparison> {
    let run = prepare(repo, req)?;
    let (entries, _) = collect(repo, &run, Some(path))?;
    let found = entries.into_iter().find(|d| {
        d.change.path.to_string_lossy() == path
            || d.change
                .old_path
                .as_ref()
                .is_some_and(|p| p.to_string_lossy() == path)
    });
    let Some(detail) = found else {
        return Err(MosaicError::git(
            "compare_file",
            format!("{path:?} has no differences in this comparison"),
        ));
    };
    let project_path = detail.change.path.clone();
    let canvas = if run.base.is_snapshot_of_commits()
        && run.target.is_snapshot_of_commits()
        && layout::canvas_folder(&project_path).is_some()
    {
        let (a, b) = (
            tree_or_empty(repo, &run.base)?,
            tree_or_empty(repo, &run.target)?,
        );
        let old = detail
            .change
            .old_path
            .clone()
            .unwrap_or_else(|| project_path.clone());
        canvas_diff(
            repo,
            &a,
            &b,
            old.as_path(),
            project_path.as_path(),
            &project_path,
        )
    } else {
        None
    };
    Ok(FileComparison {
        change: detail.change,
        textual: detail.textual,
        canvas,
        base: run.base_info,
        target: run.target_info,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::git::{Author, Git2Backend, GitBackend};
    use std::path::Path;

    fn author() -> Author {
        Author {
            name: "Ana".into(),
            email: "a@b.c".into(),
        }
    }

    fn init() -> (tempfile::TempDir, Git2Backend) {
        let dir = tempfile::tempdir().expect("tmp");
        let git = Git2Backend::new();
        git.open_or_init(dir.path()).expect("init");
        (dir, git)
    }

    fn put(dir: &Path, rel: &str, content: &str) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().expect("parent")).expect("dirs");
        std::fs::write(p, content).expect("write");
    }

    fn open(dir: &Path) -> Repository {
        Repository::open(dir).expect("open")
    }

    fn req(base: &str, target: &str) -> CompareRequest {
        CompareRequest {
            base: base.into(),
            target: target.into(),
            merge_base: false,
            include_ignored: false,
        }
    }

    fn by_path<'a>(c: &'a Comparison, path: &str) -> &'a TreeChange {
        c.entries
            .iter()
            .find(|e| e.path.to_string_lossy() == path)
            .unwrap_or_else(|| {
                panic!(
                    "{path} not in {:?}",
                    c.entries
                        .iter()
                        .map(|e| e.path.to_string())
                        .collect::<Vec<_>>()
                )
            })
    }

    fn stage(dir: &Path, rel: &str) {
        let repo = open(dir);
        let mut index = repo.index().expect("index");
        index.add_path(Path::new(rel)).expect("add");
        index.write().expect("write");
    }

    #[test]
    fn repository_without_commits_compares_the_empty_tree() {
        let (dir, _git) = init();
        put(dir.path(), "a.md", "one\n");
        put(dir.path(), "b.md", "two\n");
        stage(dir.path(), "a.md");
        let repo = open(dir.path());

        assert!(resolve_ref(&repo, "HEAD").is_err());
        assert!(refs(&repo).expect("refs").head.unborn);

        let all = compare(&repo, &req(EMPTY_TREE, WORKING_TREE)).expect("compare");
        assert_eq!(by_path(&all, "a.md").status, ChangeStatus::Added);
        assert_eq!(by_path(&all, "b.md").status, ChangeStatus::Untracked);
        assert!(all.staged_applicable);
        assert_eq!(by_path(&all, "a.md").staged, Some(ChangeStatus::Added));
        assert_eq!(
            by_path(&all, "b.md").unstaged,
            Some(ChangeStatus::Untracked)
        );
        assert_eq!(all.summary.files, 2);

        // The three comparisons are different sets of changes.
        let staged = compare(&repo, &req(EMPTY_TREE, INDEX)).expect("staged");
        assert_eq!(staged.entries.len(), 1);
        let unstaged = compare(&repo, &req(INDEX, WORKING_TREE)).expect("unstaged");
        assert_eq!(unstaged.entries.len(), 1);
        assert_eq!(unstaged.entries[0].path.to_string(), "b.md");
        assert_eq!(unstaged.entries[0].status, ChangeStatus::Untracked);
    }

    #[test]
    fn head_to_working_tree_is_the_union_with_staged_and_unstaged_parts() {
        let (dir, git) = init();
        put(dir.path(), "keep.md", "k\n");
        put(dir.path(), "edit.md", "a\nb\nc\n");
        put(dir.path(), "gone.md", "x\n");
        put(dir.path(), "flip.md", "same\n");
        git.commit("one", &author()).expect("commit");

        put(dir.path(), "edit.md", "a\nB\nc\nd\n");
        stage(dir.path(), "edit.md");
        put(dir.path(), "edit.md", "a\nB\nc\nd\ne\n"); // staged and unstaged
        std::fs::remove_file(dir.path().join("gone.md")).expect("rm");
        put(dir.path(), "flip.md", "changed\n");
        stage(dir.path(), "flip.md");
        put(dir.path(), "flip.md", "same\n"); // staged, then reverted on disk
        put(dir.path(), "new/n.md", "n\n");

        let repo = open(dir.path());
        let c = compare(&repo, &req("HEAD", WORKING_TREE)).expect("compare");
        let edit = by_path(&c, "edit.md");
        assert_eq!(edit.status, ChangeStatus::Modified);
        assert_eq!(edit.staged, Some(ChangeStatus::Modified));
        assert_eq!(edit.unstaged, Some(ChangeStatus::Modified));
        assert_eq!((edit.additions, edit.deletions), (Some(3), Some(1)));
        assert_eq!(by_path(&c, "gone.md").status, ChangeStatus::Deleted);
        assert_eq!(by_path(&c, "new/n.md").status, ChangeStatus::Untracked);
        let flip = by_path(&c, "flip.md");
        assert_eq!(flip.status, ChangeStatus::NoNetChange);
        assert_eq!(flip.staged, Some(ChangeStatus::Modified));
        assert_eq!(flip.unstaged, Some(ChangeStatus::Modified));
        assert_eq!(c.summary.no_net_change, 1);
        assert_eq!(c.summary.files, 3, "no-net-change is counted apart");
        assert!(c
            .snapshot
            .iter()
            .any(|s| s.path.to_string_lossy() == "keep.md"));
        assert!(!c
            .snapshot
            .iter()
            .any(|s| s.path.to_string_lossy() == "gone.md"));

        // Index to working tree: only the unstaged half.
        let unstaged = compare(&repo, &req(INDEX, WORKING_TREE)).expect("unstaged");
        assert!(!unstaged.staged_applicable || unstaged.entries.iter().all(|e| e.staged.is_none()));
    }

    #[test]
    fn staged_and_unstaged_do_not_apply_between_commits() {
        let (dir, git) = init();
        put(dir.path(), "a.md", "1\n");
        git.commit("one", &author()).expect("c1");
        put(dir.path(), "a.md", "2\n");
        git.commit("two", &author()).expect("c2");
        let repo = open(dir.path());
        let c = compare(&repo, &req("HEAD~1", "HEAD")).expect("compare");
        assert!(!c.staged_applicable);
        assert_eq!(c.entries.len(), 1);
        assert_eq!(c.entries[0].staged, None);
        assert_eq!(c.entries[0].unstaged, None);
        // Direct and merge-base comparisons of a linear history agree here.
        let mut r = req("HEAD~1", "HEAD");
        r.merge_base = true;
        let m = compare(&repo, &r).expect("merge base");
        assert!(m.used_merge_base);
        assert_eq!(m.entries.len(), 1);
        assert_eq!(m.effective_base.id, c.base.id);
    }

    #[test]
    fn renames_carry_old_path_similarity_and_content_changes() {
        let (dir, git) = init();
        let body: String = (0..20).map(|i| format!("line {i}\n")).collect();
        put(dir.path(), "old/name.md", &body);
        git.commit("one", &author()).expect("c1");
        std::fs::remove_file(dir.path().join("old/name.md")).expect("rm");
        put(dir.path(), "new/name.md", &format!("{body}extra\n"));
        git.commit("two", &author()).expect("c2");
        let repo = open(dir.path());
        let c = compare(&repo, &req("HEAD~1", "HEAD")).expect("compare");
        let r = by_path(&c, "new/name.md");
        assert_eq!(r.status, ChangeStatus::Renamed);
        assert_eq!(
            r.old_path.as_ref().map(|p| p.to_string()).as_deref(),
            Some("old/name.md")
        );
        assert!(
            r.similarity.is_some_and(|s| (80..100).contains(&s)),
            "{:?}",
            r.similarity
        );
        assert_eq!((r.additions, r.deletions), (Some(1), Some(0)));
        assert_eq!(c.entries.len(), 1);
    }

    #[test]
    fn binary_files_symlinks_and_modes_are_reported() {
        let (dir, git) = init();
        put(dir.path(), "bin.png", "x");
        std::fs::write(dir.path().join("bin.png"), [0u8, 159, 146, 150]).expect("bin");
        put(dir.path(), "s.sh", "echo\n");
        git.commit("one", &author()).expect("c1");
        std::fs::write(dir.path().join("bin.png"), [0u8, 1, 2, 3, 4]).expect("bin2");
        #[cfg(unix)]
        {
            use std::os::unix::fs::{symlink, PermissionsExt};
            symlink("s.sh", dir.path().join("link")).expect("link");
            let p = dir.path().join("s.sh");
            let mut perm = std::fs::metadata(&p).expect("meta").permissions();
            perm.set_mode(0o755);
            std::fs::set_permissions(&p, perm).expect("chmod");
        }
        let repo = open(dir.path());
        let c = compare(&repo, &req("HEAD", WORKING_TREE)).expect("compare");
        let bin = by_path(&c, "bin.png");
        assert!(bin.binary);
        assert_eq!((bin.additions, bin.deletions), (None, None));
        assert_eq!(bin.old_size, Some(4));
        assert_eq!(bin.new_size, Some(5));
        #[cfg(unix)]
        {
            let link = by_path(&c, "link");
            assert_eq!(link.new_kind, Some(ObjectKind::Symlink));
            assert_eq!(link.new_target.as_deref(), Some("s.sh"));
            let sh = by_path(&c, "s.sh");
            assert!(sh.mode_changed);
            assert_eq!(sh.status, ChangeStatus::Modified);
        }
    }

    #[test]
    fn fingerprint_follows_the_content_of_either_side() {
        let (dir, git) = init();
        put(dir.path(), "a.md", "1\n");
        git.commit("one", &author()).expect("c1");
        put(dir.path(), "a.md", "2\n");
        let repo = open(dir.path());
        let first = by_path(
            &compare(&repo, &req("HEAD", WORKING_TREE)).expect("c"),
            "a.md",
        )
        .fingerprint
        .clone();
        put(dir.path(), "a.md", "3\n");
        let second = by_path(
            &compare(&repo, &req("HEAD", WORKING_TREE)).expect("c"),
            "a.md",
        )
        .fingerprint
        .clone();
        assert_ne!(first, second);
    }

    #[test]
    fn invalid_references_name_the_side_that_failed() {
        let (dir, git) = init();
        put(dir.path(), "a.md", "1\n");
        git.commit("one", &author()).expect("c1");
        let repo = open(dir.path());
        let e = compare(&repo, &req("nope", "HEAD")).expect_err("base");
        assert!(e.to_string().contains("base reference"), "{e}");
        let e = compare(&repo, &req("HEAD", "nope")).expect_err("target");
        assert!(e.to_string().contains("target reference"), "{e}");
        assert!(resolve_ref(&repo, "").is_err());
        assert_eq!(
            resolve_ref(&repo, "HEAD").expect("head").kind,
            RefKind::Commit
        );
    }

    #[test]
    fn refs_lists_branches_and_tags() {
        let (dir, git) = init();
        put(dir.path(), "a.md", "1\n");
        git.commit("one", &author()).expect("c1");
        let repo = open(dir.path());
        let head = repo.head().expect("head").peel_to_commit().expect("commit");
        repo.branch("feature", &head, false).expect("branch");
        repo.tag_lightweight("v1", head.as_object(), false)
            .expect("tag");
        let r = refs(&repo).expect("refs");
        assert_eq!(r.head.branch.as_deref(), Some("main"));
        assert!(r.branches.iter().any(|b| b.name == "feature"));
        assert!(r
            .tags
            .iter()
            .any(|t| t.name == "v1" && t.spec == "refs/tags/v1"));
        assert!(compare(&repo, &req("refs/tags/v1", "feature"))
            .expect("cmp")
            .entries
            .is_empty());
    }

    #[test]
    fn file_comparison_has_the_patch_and_refuses_unchanged_paths() {
        let (dir, git) = init();
        put(dir.path(), "a.md", "one\n");
        put(dir.path(), "b.md", "same\n");
        git.commit("one", &author()).expect("c1");
        put(dir.path(), "a.md", "two\n");
        let repo = open(dir.path());
        let f = compare_file(&repo, &req("HEAD", WORKING_TREE), "a.md").expect("file");
        assert!(
            f.textual.contains("-one") && f.textual.contains("+two"),
            "{}",
            f.textual
        );
        assert_eq!(f.change.status, ChangeStatus::Modified);
        assert!(compare_file(&repo, &req("HEAD", WORKING_TREE), "b.md").is_err());
        // Untracked content is shown as additions.
        put(dir.path(), "u.md", "fresh\n");
        let u = compare_file(&repo, &req("HEAD", WORKING_TREE), "u.md").expect("untracked");
        assert!(u.textual.contains("+fresh"), "{}", u.textual);
    }

    #[test]
    fn ignored_files_only_appear_on_request() {
        let (dir, git) = init();
        put(dir.path(), ".gitignore", "*.tmp\n");
        put(dir.path(), "a.md", "1\n");
        git.commit("one", &author()).expect("c1");
        put(dir.path(), "x.tmp", "t\n");
        let repo = open(dir.path());
        let plain = compare(&repo, &req("HEAD", WORKING_TREE)).expect("plain");
        assert!(plain.entries.is_empty());
        let mut r = req("HEAD", WORKING_TREE);
        r.include_ignored = true;
        let with = compare(&repo, &r).expect("with ignored");
        assert_eq!(by_path(&with, "x.tmp").status, ChangeStatus::Ignored);
        assert_eq!(with.summary.files, 0);
        assert_eq!(with.summary.ignored, 1);
    }

    #[test]
    fn replacing_a_file_with_a_directory_is_a_deletion_plus_additions() {
        let (dir, git) = init();
        put(dir.path(), "config", "x\n");
        git.commit("one", &author()).expect("c1");
        std::fs::remove_file(dir.path().join("config")).expect("rm");
        put(dir.path(), "config/a.md", "a\n");
        git.commit("two", &author()).expect("c2");
        let repo = open(dir.path());
        let c = compare(&repo, &req("HEAD~1", "HEAD")).expect("compare");
        assert_eq!(by_path(&c, "config").status, ChangeStatus::Deleted);
        assert_eq!(by_path(&c, "config/a.md").status, ChangeStatus::Added);
    }

    #[test]
    fn similarity_is_a_percentage_of_shared_lines() {
        assert_eq!(similarity_percent(b"a\nb\n", b"a\nb\n"), 100);
        assert_eq!(similarity_percent(&[0, 1], &[0, 2]), 0);
        let s = similarity_percent(b"a\nb\nc\nd\n", b"a\nb\nc\nx\n");
        assert!((50..90).contains(&s), "{s}");
    }
}
