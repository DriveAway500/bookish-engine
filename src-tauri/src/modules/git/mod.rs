mod backend;
mod diff;
mod git2_impl;
mod status_cache;

pub use backend::{
    Author, BlameLine, CommitId, CommitInfo, CredentialsProvider, DiffResult, FileDiff,
    GitAuth, GitBackend, GitStatus, LineRange, PullReport, PushReport,
};
pub use git2_impl::Git2Backend;
pub use status_cache::StatusCache;
