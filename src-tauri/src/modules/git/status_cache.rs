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
        let status = git.status()?;
        *self.inner.lock() = Some(status.clone());
        Ok(status)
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
}
