use crate::modules::fs::Blake3Hash;

/// Per-file synchronization state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    /// Memory equals disk.
    Clean,
    /// Memory has unsaved edits.
    Dirty,
    /// Unsaved edits collide with the disk; waiting for the author.
    Conflicted,
}

/// What a disk probe found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskState {
    /// The file does not exist.
    Missing,
    /// The file exists with this raw hash.
    Hash(Blake3Hash),
}

/// Outcome of the decision table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Nothing to do.
    NoOp,
    /// Disk equals memory: adopt the disk hash and mark Clean.
    AdoptClean,
    /// Clean entry, disk changed: reload from disk.
    Reload,
    /// Dirty entry, disk changed: conflict, keep memory.
    ConflictModified,
    /// Clean entry, file gone: drop the entry.
    Remove,
    /// Dirty entry, file gone: conflict, keep memory.
    ConflictDeleted,
}

/// Pure decision over `(state, memory_hash, old_disk_hash, new_disk)`.
pub fn decide(
    state: FileState,
    memory_hash: Blake3Hash,
    old_disk_hash: Option<Blake3Hash>,
    new: DiskState,
) -> Decision {
    match new {
        DiskState::Hash(h) => {
            if Some(h) == old_disk_hash {
                return Decision::NoOp; // our own write, or just a touch
            }
            if h == memory_hash {
                return Decision::AdoptClean;
            }
            match state {
                FileState::Clean => Decision::Reload,
                FileState::Dirty => Decision::ConflictModified,
                // Already reported once; do not spam on every event.
                FileState::Conflicted => Decision::NoOp,
            }
        }
        DiskState::Missing => {
            if old_disk_hash.is_none() {
                return Decision::NoOp; // never saved yet: absence is expected
            }
            match state {
                FileState::Clean => Decision::Remove,
                FileState::Dirty => Decision::ConflictDeleted,
                FileState::Conflicted => Decision::NoOp,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::fs::hash_bytes;

    fn h(s: &str) -> Blake3Hash {
        hash_bytes(s.as_bytes())
    }

    #[test]
    fn decision_table() {
        use DiskState::*;
        use FileState::*;
        let (mem, old, new) = (h("mem"), h("old"), h("new"));
        // same as recorded disk hash → no-op
        assert_eq!(decide(Clean, old, Some(old), Hash(old)), Decision::NoOp);
        assert_eq!(decide(Dirty, mem, Some(old), Hash(old)), Decision::NoOp);
        // disk equals memory → adopt
        assert_eq!(
            decide(Dirty, mem, Some(old), Hash(mem)),
            Decision::AdoptClean
        );
        assert_eq!(
            decide(Conflicted, mem, Some(old), Hash(mem)),
            Decision::AdoptClean
        );
        // clean + changed → reload
        assert_eq!(decide(Clean, old, Some(old), Hash(new)), Decision::Reload);
        // dirty + changed to something else → conflict
        assert_eq!(
            decide(Dirty, mem, Some(old), Hash(new)),
            Decision::ConflictModified
        );
        // already conflicted → silent
        assert_eq!(
            decide(Conflicted, mem, Some(old), Hash(new)),
            Decision::NoOp
        );
        // missing
        assert_eq!(decide(Clean, old, Some(old), Missing), Decision::Remove);
        assert_eq!(
            decide(Dirty, mem, Some(old), Missing),
            Decision::ConflictDeleted
        );
        assert_eq!(decide(Conflicted, mem, Some(old), Missing), Decision::NoOp);
        // never saved + missing → expected
        assert_eq!(decide(Dirty, mem, None, Missing), Decision::NoOp);
        // never saved but the file appeared with other content → conflict
        assert_eq!(
            decide(Dirty, mem, None, Hash(new)),
            Decision::ConflictModified
        );
    }
}
