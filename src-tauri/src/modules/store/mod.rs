mod conflict;
mod events;
mod files;
mod state;

pub use events::{DomainEvent, ExternalKind};
pub use state::{DirtySummary, PersistErrorSnapshot, PopulatedEntry, ProjectState, ReconcileReport};
pub use files::FileEntrySnapshot;
