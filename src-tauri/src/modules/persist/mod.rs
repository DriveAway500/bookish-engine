//! Write-behind persistence worker: debounced, coalesced, ordered, drift-safe.

mod command;
mod io;
mod worker;

pub use command::{
    PersistCallback, PersistCommand, PersistError, PersistErrorKind, PersistOptions,
};
pub use worker::PersistWorker;
