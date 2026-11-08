//! In-memory source of truth for the open project. Reads never touch the disk;
//! writes mutate memory and enqueue persistence.

mod conflict;
mod events;
mod files;
mod state;
mod sync;
#[cfg(test)]
mod tests;

pub use conflict::{decide, Decision, DiskState, FileState};
pub use events::{DomainEvent, ExternalKind};
pub use state::{
    is_loadable_path, load_populated, DirtySummary, FileEntrySnapshot, PopulatedEntry,
    ProjectState, ReconcileReport, Resolution, MAX_LOAD_BYTES, PROJECT_FILES,
};
