use std::sync::Arc;

use parking_lot::Mutex;

use super::backend::{GitBackend, GitStatus};
use crate::modules::error::MosaicResult;

/// Cached [`GitStatus`]. It has no timer: the project decides when to refresh.
pub struct StatusCache {
    inner: Mutex<Option<GitStatus>>,
}

impl StatusCache {
    /// Empty cache.
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(None),
        })
    }

    /// Cached value, if any.
    pub fn get(&self) -> Option<GitStatus> {
        self.inner.lock().clone()
    }

    /// Drops the cached value.
    pub fn invalidate(&self) {
        *self.inner.lock() = None;
    }

    /// Recomputes the status through `git` and caches it.
    pub fn refresh(&self, git: &dyn GitBackend) -> MosaicResult<GitStatus> {
        self.refresh_with_change(git).map(|(status, _)| status)
    }

    /// Recomputes the status and reports whether any status field changed.
    pub fn refresh_with_change(&self, git: &dyn GitBackend) -> MosaicResult<(GitStatus, bool)> {
        let status = git.status()?;
        let mut cached = self.inner.lock();
        let changed = cached.as_ref() != Some(&status);
        *cached = Some(status.clone());
        Ok((status, changed))
    }
}

#[cfg(test)]
mod tests {
    use super::super::git2_impl::Git2Backend;
    use super::*;

    #[test]
    fn get_invalidate_refresh() {
        let dir = tempfile::tempdir().expect("tmp");
        let git = Git2Backend::new();
        git.open_or_init(dir.path()).expect("init");
        std::fs::write(dir.path().join("a.md"), "x").expect("w");
        let cache = StatusCache::new();
        assert!(cache.get().is_none());
        let s = cache.refresh(&git).expect("refresh");
        assert_eq!(s.total(), 1);
        assert_eq!(cache.get(), Some(s));
        cache.invalidate();
        assert!(cache.get().is_none());
    }

    #[test]
    fn detects_changed_paths_when_the_total_stays_the_same() {
        let dir = tempfile::tempdir().expect("tmp");
        let git = Git2Backend::new();
        git.open_or_init(dir.path()).expect("init");
        std::fs::write(dir.path().join("a.png"), b"a").expect("write a");
        let cache = StatusCache::new();
        let (first, changed) = cache.refresh_with_change(&git).expect("first refresh");
        assert!(changed);
        assert_eq!(first.total(), 1);

        std::fs::remove_file(dir.path().join("a.png")).expect("remove a");
        std::fs::write(dir.path().join("b.png"), b"b").expect("write b");
        let (second, changed) = cache.refresh_with_change(&git).expect("second refresh");
        assert!(changed);
        assert_eq!(second.total(), first.total());
        assert_eq!(second.untracked[0].to_string(), "b.png");

        let (_, changed) = cache.refresh_with_change(&git).expect("unchanged refresh");
        assert!(!changed);
    }
}
