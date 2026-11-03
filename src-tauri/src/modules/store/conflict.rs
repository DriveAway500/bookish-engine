use crate::modules::error::ConflictKind;
use crate::modules::fs::Blake3Hash;
use crate::modules::store::files::FileEntry;

pub(super) enum ExternalDecision {
    Ignore,
    Replace,
    Conflict(ConflictKind),
}

pub(super) fn decide(entry: Option<&FileEntry>, disk_hash: Option<Blake3Hash>) -> ExternalDecision {
    let Some(entry) = entry else {
        return if disk_hash.is_some() { ExternalDecision::Replace } else { ExternalDecision::Ignore };
    };
    if disk_hash == Some(entry.on_disk_hash) {
        ExternalDecision::Ignore
    } else if entry.dirty && disk_hash.is_none() {
        ExternalDecision::Conflict(ConflictKind::DeletedExternally)
    } else if entry.dirty {
        ExternalDecision::Conflict(ConflictKind::DirtyVsExternal)
    } else {
        ExternalDecision::Replace
    }
}
