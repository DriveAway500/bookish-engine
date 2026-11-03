use crate::modules::store::DomainEvent;
use tauri::{AppHandle, Emitter, Runtime};
use tokio::sync::broadcast;

pub fn event_name(event: &DomainEvent) -> &'static str {
    match event {
        DomainEvent::FileSaved { .. } => "file:saved",
        DomainEvent::ExternalChange { .. } => "file:external-change",
        DomainEvent::Conflict { .. } => "file:conflict",
        DomainEvent::DirtyChanged { .. } => "project:dirty-changed",
        DomainEvent::UncommittedChanged { .. } => "project:uncommitted-changed",
        DomainEvent::TreeChanged => "project:tree-changed",
    }
}

pub fn spawn_event_bridge<R: Runtime>(app: AppHandle<R>, mut rx: broadcast::Receiver<DomainEvent>) {
    tauri::async_runtime::spawn(async move {
        while let Ok(event) = rx.recv().await {
            let _ = app.emit(event_name(&event), &event);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::error::ConflictKind;
    use crate::modules::paths::ProjectPath;

    #[test]
    fn maps_every_domain_event_to_a_stable_name() {
        let path = ProjectPath::new("chapter.md").unwrap();
        let events = [
            (DomainEvent::FileSaved { path: path.clone() }, "file:saved"),
            (DomainEvent::ExternalChange { path: path.clone(), kind: crate::modules::store::ExternalKind::Modified }, "file:external-change"),
            (DomainEvent::Conflict { path, kind: ConflictKind::DirtyVsExternal }, "file:conflict"),
            (DomainEvent::DirtyChanged { count: 1 }, "project:dirty-changed"),
            (DomainEvent::UncommittedChanged { count: 1 }, "project:uncommitted-changed"),
            (DomainEvent::TreeChanged, "project:tree-changed"),
        ];
        for (event, expected) in events {
            assert_eq!(event_name(&event), expected);
        }
    }
}
