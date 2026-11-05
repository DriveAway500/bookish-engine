//! Shared error type. Leaf module: depends on nothing else in the crate.

mod serialize;
mod types;

pub use types::{ConflictKind, MosaicError, MosaicResult};
