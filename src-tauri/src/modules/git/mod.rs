//! Git behind a trait. Blocking API; operates on the working tree on disk and
//! never sees the store.

mod backend;
mod compare;
mod diff;
mod git2_impl;
mod status_cache;

pub use backend::{
    Author, BlameLine, CommitId, CommitInfo, CredentialsProvider, DiffResult, FileDiff, GitAuth,
    GitBackend, GitRemote, GitRemoteConfig, GitStatus, LineRange, PullReport, PushReport,
};
pub use compare::{
    ChangeStatus, CompareRequest, CompareSummary, Comparison, FileComparison, GitRefs, HeadInfo,
    ObjectKind, RefInfo, RefKind, ResolvedRef, SnapshotEntry, TreeChange, EMPTY_TREE, INDEX,
    WORKING_TREE,
};
pub use git2_impl::Git2Backend;
pub use status_cache::StatusCache;
