use crate::modules::error::ConflictKind;
use crate::modules::paths::ProjectPath;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DomainEvent {
    FileSaved { path: ProjectPath },
    ExternalChange { path: ProjectPath, kind: ExternalKind },
    Conflict { path: ProjectPath, kind: ConflictKind },
    DirtyChanged { count: usize },
    UncommittedChanged { count: usize },
    TreeChanged,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub enum ExternalKind {
    Modified,
    Created,
    Removed,
}
