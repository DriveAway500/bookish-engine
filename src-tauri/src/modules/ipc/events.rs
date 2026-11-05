//! Maps domain events to the channel names the frontend listens on.

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Runtime};
use tokio::sync::broadcast::{error::RecvError, Receiver};

use crate::modules::project::Project;
use crate::modules::store::DomainEvent;

/// `FileSaved`.
pub const FILE_SAVED: &str = "file:saved";
/// `SaveFailed`.
pub const FILE_SAVE_FAILED: &str = "file:save-failed";
/// `ExternalChange`.
pub const FILE_EXTERNAL_CHANGE: &str = "file:external-change";
/// `Conflict`.
pub const FILE_CONFLICT: &str = "file:conflict";
/// `DirtyChanged`.
pub const PROJECT_DIRTY_CHANGED: &str = "project:dirty-changed";
/// `UncommittedChanged`.
pub const PROJECT_UNCOMMITTED_CHANGED: &str = "project:uncommitted-changed";
/// `TreeChanged`.
pub const PROJECT_TREE_CHANGED: &str = "project:tree-changed";
/// Emitted when the receiver lagged: the frontend reloads tree and counters.
pub const PROJECT_RESYNC: &str = "project:resync";

/// Channel for a domain event (matches `BackendEventMap` in `types.ts`).
pub fn event_name(ev: &DomainEvent) -> &'static str {
    match ev {
        DomainEvent::FileSaved { .. } => FILE_SAVED,
        DomainEvent::SaveFailed { .. } => FILE_SAVE_FAILED,
        DomainEvent::ExternalChange { .. } => FILE_EXTERNAL_CHANGE,
        DomainEvent::Conflict { .. } => FILE_CONFLICT,
        DomainEvent::DirtyChanged { .. } => PROJECT_DIRTY_CHANGED,
        DomainEvent::UncommittedChanged { .. } => PROJECT_UNCOMMITTED_CHANGED,
        DomainEvent::TreeChanged => PROJECT_TREE_CHANGED,
    }
}

/// Forwards a project's events to the window until the project is dropped.
pub fn forward<R: Runtime>(app: AppHandle<R>, project: &Arc<Project>) {
    spawn_event_bridge(app, project.subscribe());
}

/// Emits every event of `rx` to the frontend. If the receiver lags, the
/// frontend is told to resync (`project:resync`); the loop ends when the
/// channel closes. Emit failures are logged, never panics.
pub fn spawn_event_bridge<R: Runtime>(app: AppHandle<R>, mut rx: Receiver<DomainEvent>) {
    tauri::async_runtime::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    if let Err(e) = app.emit(event_name(&ev), &ev) {
                        tracing::warn!("could not emit {}: {e}", event_name(&ev));
                    }
                }
                Err(RecvError::Lagged(n)) => {
                    tracing::warn!("event receiver lagged by {n}; asking the frontend to resync");
                    if let Err(e) = app.emit(PROJECT_RESYNC, ()) {
                        tracing::warn!("could not emit resync: {e}");
                    }
                }
                Err(RecvError::Closed) => break,
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::paths::ProjectPath;

    #[test]
    fn names_match_the_bridge() {
        let p = ProjectPath::new("a.md").expect("p");
        assert_eq!(
            event_name(&DomainEvent::FileSaved { path: p }),
            "file:saved"
        );
        assert_eq!(
            event_name(&DomainEvent::TreeChanged),
            "project:tree-changed"
        );
        assert_eq!(
            event_name(&DomainEvent::DirtyChanged { count: 1 }),
            "project:dirty-changed"
        );
        assert_eq!(
            event_name(&DomainEvent::UncommittedChanged { count: 1 }),
            "project:uncommitted-changed"
        );
    }
}
