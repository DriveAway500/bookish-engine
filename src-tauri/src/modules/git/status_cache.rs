use super::backend::{GitBackend, GitStatus};
use crate::modules::error::{MosaicError, MosaicResult};
use std::sync::{Arc, Mutex};

pub struct StatusCache {
    value: Mutex<Option<GitStatus>>,
}

impl StatusCache {
    pub fn new() -> Arc<Self> {
        Arc::new(Self { value: Mutex::new(None) })
    }

    pub fn get(&self) -> Option<GitStatus> {
        self.value.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    pub fn invalidate(&self) {
        *self.value.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
    }

    pub fn refresh(&self, backend: &dyn GitBackend) -> MosaicResult<GitStatus> {
        let value = backend.status()?;
        *self.value.lock().map_err(|_| MosaicError::internal("status cache lock poisoned"))? = Some(value.clone());
        Ok(value)
    }
}
