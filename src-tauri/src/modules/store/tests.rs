use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use tempfile::TempDir;
use tokio::sync::{broadcast, mpsc};

use super::*;
use crate::modules::canvas::{CanvasMeta, Connection, PieceLayout};
use crate::modules::error::{ConflictKind, MosaicError};
use crate::modules::fs::{hash_bytes, Encoding, FsEvent};
use crate::modules::paths::{layout, EntryKind, ProjectPath};
use crate::modules::persist::{PersistCommand, PersistError, PersistErrorKind};

struct Fx {
    dir: TempDir,
    st: Arc<ProjectState>,
    cmds: mpsc::Receiver<PersistCommand>,
    evs: broadcast::Receiver<DomainEvent>,
}

fn fx_with(cap: usize) -> Fx {
    let dir = tempfile::tempdir().expect("tmp");
    let (tx, cmds) = mpsc::channel(cap);
    let (etx, evs) = broadcast::channel(256);
    let st = ProjectState::new(dir.path().to_path_buf(), tx, etx);
    Fx { dir, st, cmds, evs }
}

fn fx() -> Fx {
    fx_with(64)
}

fn p(s: &str) -> ProjectPath {
    ProjectPath::new(s).expect("path")
}

fn entry(path: &str, content: &str) -> PopulatedEntry {
    PopulatedEntry {
        path: p(path),
        content: content.into(),
        hash: hash_bytes(content.as_bytes()),
        encoding: Encoding::Utf8,
        modified: std::time::SystemTime::UNIX_EPOCH,
        size: content.len() as u64,
    }
}

impl Fx {
    /// Writes the file on disk AND loads it clean into the store.
    fn seed(&self, path: &str, content: &str) {
        let abs = self.dir.path().join(path);
        fs::create_dir_all(abs.parent().expect("parent")).expect("mkdir");
        fs::write(&abs, content).expect("write");
        let e = load_populated(self.dir.path(), &p(path)).expect("load");
        self.st.populate(vec![e]).expect("populate");
        // make parents known as directories
        let mut parent = p(path).parent_folder();
        while let Some(d) = parent {
            if d.is_root() {
                break;
            }
            self.st.tree_upsert(crate::modules::paths::DirEntry {
                path: d.clone(),
                kind: EntryKind::Dir,
                size: 0,
                modified: std::time::SystemTime::UNIX_EPOCH,
            });
            parent = d.parent_folder();
        }
    }
    fn events(&mut self) -> Vec<DomainEvent> {
        let mut v = Vec::new();
        while let Ok(e) = self.evs.try_recv() {
            v.push(e);
        }
        v
    }
    fn commands(&mut self) -> Vec<PersistCommand> {
        let mut v = Vec::new();
        while let Ok(c) = self.cmds.try_recv() {
            v.push(c);
        }
        v
    }
}

#[test]
fn reads_never_touch_the_disk() {
    let (tx, _rx) = mpsc::channel(8);
    let (etx, _erx) = broadcast::channel(8);
    let st = ProjectState::new("/definitely/not/a/real/dir".into(), tx, etx);
    st.populate(vec![entry("a.md", "hello")]).expect("populate");
    assert_eq!(st.read_file(&p("a.md")).as_deref(), Some("hello"));
    assert!(st.file_snapshot(&p("a.md")).is_some());
    assert!(st.contains(&p("a.md")));
    assert_eq!(st.tree().len(), 1);
    assert_eq!(st.list_dir(&ProjectPath::root()).len(), 1);
    assert!(st.read_file(&p("nope.md")).is_none());
}

#[test]
fn write_then_completed_cycle() {
    let mut f = fx();
    f.st.populate(vec![entry("a.md", "v0")]).expect("populate");
    f.events();
    f.st.write_file(&p("a.md"), "v1".into()).expect("write");
    assert_eq!(
        f.st.dirty_summary(),
        DirtySummary {
            pending_writes: 1,
            in_flight: 1
        }
    );
    let snap = f.st.file_snapshot(&p("a.md")).expect("snap");
    assert!(snap.dirty && !snap.conflicted);
    let cmds = f.commands();
    match &cmds[..] {
        [PersistCommand::Write {
            path,
            snapshot,
            content_hash,
            expected_disk_hash,
        }] => {
            assert_eq!(path, &p("a.md"));
            assert_eq!(snapshot.as_str(), "v1");
            assert_eq!(*content_hash, hash_bytes(b"v1"));
            assert_eq!(*expected_disk_hash, Some(hash_bytes(b"v0")));
        }
        other => panic!("unexpected commands: {}", other.len()),
    }
    assert_eq!(f.events(), vec![DomainEvent::DirtyChanged { count: 1 }]);
    f.st.on_persist_completed(&p("a.md"), hash_bytes(b"v1"));
    assert_eq!(
        f.st.dirty_summary(),
        DirtySummary {
            pending_writes: 0,
            in_flight: 0
        }
    );
    assert_eq!(
        f.events(),
        vec![
            DomainEvent::FileSaved { path: p("a.md") },
            DomainEvent::DirtyChanged { count: 0 }
        ]
    );
}

#[test]
fn coalesced_writes_keep_the_count_consistent() {
    let mut f = fx();
    f.st.populate(vec![entry("a.md", "v0")]).expect("populate");
    f.events();
    for c in ["1", "2", "3"] {
        f.st.write_file(&p("a.md"), c.into()).expect("write");
    }
    assert_eq!(f.st.dirty_summary().pending_writes, 1);
    let dirty_events: Vec<_> = f
        .events()
        .into_iter()
        .filter(|e| matches!(e, DomainEvent::DirtyChanged { .. }))
        .collect();
    assert_eq!(dirty_events, vec![DomainEvent::DirtyChanged { count: 1 }]);
    // identical content is a no-op
    f.st.write_file(&p("a.md"), "3".into()).expect("noop");
    assert_eq!(f.commands().len(), 3);
    f.st.on_persist_completed(&p("a.md"), hash_bytes(b"3"));
    assert_eq!(
        f.st.dirty_summary(),
        DirtySummary {
            pending_writes: 0,
            in_flight: 0
        }
    );
}

#[test]
fn stale_completion_keeps_dirty() {
    let mut f = fx();
    f.st.populate(vec![entry("a.md", "v0")]).expect("populate");
    f.st.write_file(&p("a.md"), "v1".into()).expect("w");
    f.st.write_file(&p("a.md"), "v2".into()).expect("w");
    f.events();
    f.st.on_persist_completed(&p("a.md"), hash_bytes(b"v1"));
    let snap = f.st.file_snapshot(&p("a.md")).expect("snap");
    assert!(snap.dirty);
    assert_eq!(snap.on_disk_hash, Some(hash_bytes(b"v1")));
    assert_eq!(f.events(), vec![DomainEvent::FileSaved { path: p("a.md") }]);
    assert_eq!(
        f.st.dirty_summary().in_flight,
        1,
        "newer write is still queued"
    );
}

#[test]
fn read_only_entries_reject_writes() {
    let f = fx();
    let mut e = entry("bin.md", "");
    e.encoding = Encoding::Binary;
    let mut lossy = entry("lossy.md", "a\u{fffd}");
    lossy.encoding = Encoding::LossyUtf8;
    f.st.populate(vec![e, lossy]).expect("populate");
    for name in ["bin.md", "lossy.md"] {
        assert!(matches!(
            f.st.write_file(&p(name), "x".into()),
            Err(MosaicError::Unsupported { .. })
        ));
        assert!(f.st.file_snapshot(&p(name)).expect("s").read_only);
    }
    assert!(matches!(
        f.st.write_file(&p("ghost.md"), "x".into()),
        Err(MosaicError::NotFound { .. })
    ));
}

#[test]
fn create_file_and_dir_rules() {
    let mut f = fx();
    assert!(matches!(
        f.st.create_file(&p("sub/a.md")),
        Err(MosaicError::NotFound { .. })
    ));
    f.st.create_dir(&p("sub")).expect("dir");
    f.st.create_file(&p("sub/a.md")).expect("file");
    assert!(matches!(
        f.st.create_file(&p("sub/a.md")),
        Err(MosaicError::AlreadyExists { .. })
    ));
    assert!(matches!(
        f.st.create_dir(&p("sub")),
        Err(MosaicError::AlreadyExists { .. })
    ));
    assert!(f.st.create_file(&ProjectPath::root()).is_err());
    let cmds = f.commands();
    assert!(matches!(cmds[0], PersistCommand::CreateDir { .. }));
    match &cmds[1] {
        PersistCommand::Write {
            expected_disk_hash, ..
        } => assert_eq!(*expected_disk_hash, None),
        _ => panic!("expected write"),
    }
    assert_eq!(f.st.dirty_summary().pending_writes, 1);
    assert!(f.events().contains(&DomainEvent::TreeChanged));
}

fn canvas_fixture(f: &Fx) {
    f.seed("chars/john.md", "john");
    f.seed("chars/anna.md", "anna");
    let mut m = CanvasMeta::new(p("chars"));
    let lay = PieceLayout {
        x: 1.0,
        y: 2.0,
        w: 10.0,
        h: 10.0,
        collapsed: false,
        ignored: false,
    };
    m.pieces.insert(p("chars/john.md"), lay);
    m.pieces.insert(p("chars/anna.md"), lay);
    let json = String::from_utf8(m.to_json().expect("json")).expect("utf8");
    f.seed(&canvas_path("chars"), &json);
}

/// Where the canvas of `folder` lives (empty = project root).
fn canvas_path(folder: &str) -> String {
    let folder = if folder.is_empty() {
        ProjectPath::root()
    } else {
        p(folder)
    };
    layout::canvas_file(&folder)
        .expect("canvas file")
        .to_string()
}

#[test]
fn folder_rename_moves_entries_and_canvas_data() {
    let mut f = fx();
    canvas_fixture(&f);
    assert!(f.st.get_canvas(&p("chars")).is_some());
    f.st.rename(&p("chars"), &p("people")).expect("rename");
    assert!(f.st.read_file(&p("people/john.md")).is_some());
    assert!(f.st.read_file(&p(&canvas_path("people"))).is_some());
    assert!(f.st.read_file(&p(&canvas_path("chars"))).is_none());
    assert!(f.st.read_file(&p("chars/john.md")).is_none());
    assert!(f.st.get_canvas(&p("chars")).is_none());
    let meta = f.st.get_canvas(&p("people")).expect("canvas re-keyed");
    assert_eq!(meta.folder, p("people"));
    assert!(meta.pieces.contains_key(&p("people/john.md")));
    assert!(f.st.tree().iter().all(|d| !d.path.starts_with(&p("chars"))));
    let cmds = f.commands();
    assert!(
        matches!(&cmds[0], PersistCommand::Rename { from, to } if *from == p("chars") && *to == p("people"))
    );
    assert!(matches!(&cmds[1], PersistCommand::Rename { from, to }
        if *from == p(".mosaicplus/canvases/chars") && *to == p(".mosaicplus/canvases/people")));
    // the canvas still loads after the rename
    f.st.load_canvas(&p("people")).expect("load");
}

#[test]
fn rename_guards() {
    let f = fx();
    f.seed("a/x.md", "x");
    f.seed("b.md", "b");
    assert!(matches!(
        f.st.rename(&p("b.md"), &p("a/x.md")),
        Err(MosaicError::AlreadyExists { .. })
    ));
    assert!(matches!(
        f.st.rename(&p("zzz"), &p("y")),
        Err(MosaicError::NotFound { .. })
    ));
    assert!(f.st.rename(&p("a"), &p("a/sub")).is_err());
    assert!(f.st.rename(&p("b.md"), &p("missing/b.md")).is_err());
    assert!(f.st.rename(&ProjectPath::root(), &p("q")).is_err());
}

#[test]
fn dirty_file_rename_resettles_under_new_name() {
    let mut f = fx();
    f.seed("a.md", "v0");
    f.st.write_file(&p("a.md"), "v1".into()).expect("w");
    f.commands();
    f.st.rename(&p("a.md"), &p("b.md")).expect("rename");
    let cmds = f.commands();
    assert!(matches!(cmds[0], PersistCommand::Rename { .. }));
    assert!(matches!(&cmds[1], PersistCommand::Write { path, .. } if *path == p("b.md")));
    assert_eq!(f.st.dirty_summary().pending_writes, 1);
}

#[test]
fn delete_recurses_and_fixes_counters() {
    let mut f = fx();
    canvas_fixture(&f);
    f.st.write_file(&p("chars/john.md"), "edited".into())
        .expect("w");
    assert_eq!(f.st.dirty_summary().pending_writes, 1);
    f.commands();
    f.events();
    f.st.delete(&p("chars")).expect("delete");
    assert_eq!(
        f.st.dirty_summary(),
        DirtySummary {
            pending_writes: 0,
            in_flight: 0
        }
    );
    assert!(f.st.read_file(&p("chars/anna.md")).is_none());
    assert!(f.st.get_canvas(&p("chars")).is_none());
    assert!(f.st.tree().is_empty());
    // the folder and the canvas data mirrored for it both go away
    assert!(matches!(&f.commands()[..],
        [PersistCommand::Delete { path: a }, PersistCommand::Delete { path: b }]
            if *a == p("chars") && *b == p(".mosaicplus/canvases/chars")));
    let evs = f.events();
    assert!(evs.contains(&DomainEvent::DirtyChanged { count: 0 }));
    assert!(evs.contains(&DomainEvent::TreeChanged));
    assert!(matches!(
        f.st.delete(&p("chars")),
        Err(MosaicError::NotFound { .. })
    ));
}

#[test]
fn full_channel_defers_then_resync_delivers_in_order() {
    let mut f = fx_with(1);
    f.st.populate(vec![entry("a.md", "0"), entry("b.md", "0")])
        .expect("populate");
    f.st.write_file(&p("a.md"), "1".into()).expect("w"); // fills the channel
    f.st.write_file(&p("b.md"), "1".into()).expect("w"); // Full → deferred
    assert_eq!(f.st.dirty_summary().pending_writes, 2);
    assert_eq!(f.st.dirty_summary().in_flight, 1);
    assert_eq!(f.commands().len(), 1);
    f.st.resync_persist_queue();
    let cmds = f.commands();
    assert!(matches!(&cmds[..], [PersistCommand::Write { path, .. }] if *path == p("b.md")));
    assert_eq!(f.st.dirty_summary().in_flight, 2);

    // A rename that hits a full queue must keep later writes behind it.
    let mut g = fx_with(1);
    g.seed("x.md", "0");
    g.st.write_file(&p("x.md"), "1".into()).expect("w"); // channel full
    g.st.rename(&p("x.md"), &p("y.md")).expect("rename"); // deferred
    g.st.write_file(&p("y.md"), "2".into()).expect("w"); // must wait behind rename
    assert_eq!(g.commands().len(), 1);
    g.st.resync_persist_queue();
    let first = g.commands();
    assert!(matches!(first[0], PersistCommand::Rename { .. }));
    g.st.resync_persist_queue();
    let rest = g.commands();
    assert!(rest
        .iter()
        .any(|c| matches!(c, PersistCommand::Write { path, snapshot, .. }
        if *path == p("y.md") && snapshot.as_str() == "2")));
}

#[test]
fn persist_errors_drift_and_failure() {
    let mut f = fx();
    f.st.populate(vec![entry("a.md", "0"), entry("b.md", "0")])
        .expect("populate");
    f.st.write_file(&p("a.md"), "mine".into()).expect("w");
    f.st.write_file(&p("b.md"), "mine".into()).expect("w");
    f.events();
    f.st.on_persist_error(PersistError {
        path: Some(p("a.md")),
        kind: PersistErrorKind::DriftDetected,
        message: "drift".into(),
    });
    assert!(f.st.file_snapshot(&p("a.md")).expect("s").conflicted);
    let evs = f.events();
    assert!(evs.iter().any(|e| matches!(
        e,
        DomainEvent::SaveFailed {
            kind: PersistErrorKind::DriftDetected,
            ..
        }
    )));
    assert!(evs.contains(&DomainEvent::Conflict {
        path: p("a.md"),
        kind: ConflictKind::DirtyVsExternal
    }));
    assert_eq!(
        f.st.dirty_summary().pending_writes,
        2,
        "conflicted still counts as unsaved"
    );
    // Conflicted accepts edits but does not enqueue.
    f.commands();
    f.st.write_file(&p("a.md"), "mine2".into())
        .expect("edit while conflicted");
    assert!(f.commands().is_empty());
    // WriteFailed → retried later by resync (after its delay).
    f.st.on_persist_error(PersistError {
        path: Some(p("b.md")),
        kind: PersistErrorKind::WriteFailed,
        message: "disk full".into(),
    });
    f.st.resync_persist_queue();
    assert!(f.commands().is_empty(), "retry is delayed");
    assert_eq!(f.st.dirty_summary().in_flight, 0);
}

fn external_edit(f: &Fx, rel: &str, content: &str) {
    fs::write(f.dir.path().join(rel), content).expect("external write");
}

#[test]
fn fs_event_clean_file_reloads() {
    let mut f = fx();
    f.seed("a.md", "old");
    f.events();
    external_edit(&f, "a.md", "from outside");
    f.st.on_fs_event(FsEvent::Modified(f.dir.path().join("a.md")))
        .expect("event");
    assert_eq!(f.st.read_file(&p("a.md")).as_deref(), Some("from outside"));
    assert_eq!(
        f.events(),
        vec![DomainEvent::ExternalChange {
            path: p("a.md"),
            kind: ExternalKind::Modified
        }]
    );
    // our own write / a touch is a no-op
    f.st.on_fs_event(FsEvent::Modified(f.dir.path().join("a.md")))
        .expect("event");
    assert!(f.events().is_empty());
}

#[test]
fn fs_event_dirty_file_conflicts_once_and_keeps_memory() {
    let mut f = fx();
    f.seed("a.md", "old");
    f.st.write_file(&p("a.md"), "mine".into()).expect("w");
    // pretend the write already completed or failed so the event is not ignored
    f.st.on_persist_error(PersistError {
        path: Some(p("a.md")),
        kind: PersistErrorKind::Cancelled,
        message: "x".into(),
    });
    f.events();
    external_edit(&f, "a.md", "theirs");
    for _ in 0..3 {
        f.st.on_fs_event(FsEvent::Modified(f.dir.path().join("a.md")))
            .expect("event");
    }
    assert_eq!(f.st.read_file(&p("a.md")).as_deref(), Some("mine"));
    let conflicts: Vec<_> = f
        .events()
        .into_iter()
        .filter(|e| matches!(e, DomainEvent::Conflict { .. }))
        .collect();
    assert_eq!(
        conflicts,
        vec![DomainEvent::Conflict {
            path: p("a.md"),
            kind: ConflictKind::DirtyVsExternal
        }]
    );
}

#[test]
fn fs_event_in_flight_entries_are_ignored() {
    let mut f = fx();
    f.seed("a.md", "old");
    f.st.write_file(&p("a.md"), "mine".into()).expect("w");
    f.events();
    external_edit(&f, "a.md", "theirs");
    f.st.on_fs_event(FsEvent::Modified(f.dir.path().join("a.md")))
        .expect("event");
    assert!(f.events().is_empty());
}

#[test]
fn fs_event_removed_and_created() {
    let mut f = fx();
    f.seed("clean.md", "c");
    f.seed("dirty.md", "d");
    f.st.write_file(&p("dirty.md"), "d2".into()).expect("w");
    f.st.on_persist_error(PersistError {
        path: Some(p("dirty.md")),
        kind: PersistErrorKind::Cancelled,
        message: "x".into(),
    });
    f.events();
    fs::remove_file(f.dir.path().join("clean.md")).expect("rm");
    fs::remove_file(f.dir.path().join("dirty.md")).expect("rm");
    f.st.on_fs_event(FsEvent::Removed(f.dir.path().join("clean.md")))
        .expect("e");
    f.st.on_fs_event(FsEvent::Removed(f.dir.path().join("dirty.md")))
        .expect("e");
    let evs = f.events();
    assert!(evs.contains(&DomainEvent::ExternalChange {
        path: p("clean.md"),
        kind: ExternalKind::Removed
    }));
    assert!(evs.contains(&DomainEvent::TreeChanged));
    assert!(evs.contains(&DomainEvent::Conflict {
        path: p("dirty.md"),
        kind: ConflictKind::DeletedExternally
    }));
    assert!(f.st.read_file(&p("clean.md")).is_none());
    assert_eq!(f.st.read_file(&p("dirty.md")).as_deref(), Some("d2"));

    external_edit(&f, "new.md", "brand new");
    f.st.on_fs_event(FsEvent::Created(f.dir.path().join("new.md")))
        .expect("e");
    let evs = f.events();
    assert!(evs.contains(&DomainEvent::ExternalChange {
        path: p("new.md"),
        kind: ExternalKind::Created
    }));
    assert!(evs.contains(&DomainEvent::TreeChanged));
    assert_eq!(f.st.read_file(&p("new.md")).as_deref(), Some("brand new"));
}

#[test]
fn fs_event_ignores_git_temp_and_outside() {
    let mut f = fx();
    f.seed("a.md", "x");
    f.events();
    for path in [
        f.dir.path().join(".git/HEAD"),
        f.dir.path().join(".mosaic-tmp-abc"),
        Path::new("/somewhere/else/a.md").to_path_buf(),
    ] {
        f.st.on_fs_event(FsEvent::Modified(path)).expect("e");
    }
    f.st.on_fs_event(FsEvent::Bulk).expect("bulk");
    assert!(f.events().is_empty());
}

#[test]
fn resolve_conflict_both_ways() {
    let mut f = fx();
    f.seed("a.md", "old");
    f.seed("b.md", "old");
    for n in ["a.md", "b.md"] {
        f.st.write_file(&p(n), "mine".into()).expect("w");
        f.st.on_persist_error(PersistError {
            path: Some(p(n)),
            kind: PersistErrorKind::DriftDetected,
            message: "drift".into(),
        });
        external_edit(&f, n, "theirs");
    }
    f.commands();
    f.events();
    f.st.resolve_conflict(&p("a.md"), Resolution::KeepMine)
        .expect("keep");
    let cmds = f.commands();
    match &cmds[..] {
        [PersistCommand::Write {
            path,
            expected_disk_hash,
            snapshot,
            ..
        }] => {
            assert_eq!(path, &p("a.md"));
            assert_eq!(snapshot.as_str(), "mine");
            assert_eq!(*expected_disk_hash, Some(hash_bytes(b"theirs")));
        }
        _ => panic!("expected one write"),
    }
    assert!(!f.st.file_snapshot(&p("a.md")).expect("s").conflicted);

    f.st.resolve_conflict(&p("b.md"), Resolution::TakeTheirs)
        .expect("take");
    assert_eq!(f.st.read_file(&p("b.md")).as_deref(), Some("theirs"));
    let snap = f.st.file_snapshot(&p("b.md")).expect("s");
    assert!(!snap.dirty && !snap.conflicted);
    assert!(f.events().contains(&DomainEvent::ExternalChange {
        path: p("b.md"),
        kind: ExternalKind::Modified
    }));
    assert_eq!(f.st.dirty_summary().pending_writes, 1);
    // resolving a non-conflicted file is a no-op
    f.st.resolve_conflict(&p("b.md"), Resolution::KeepMine)
        .expect("noop");
    assert!(f
        .st
        .resolve_conflict(&p("ghost.md"), Resolution::KeepMine)
        .is_err());
}

#[test]
fn take_theirs_when_deleted_removes_the_entry() {
    let f = fx();
    f.seed("a.md", "old");
    f.st.write_file(&p("a.md"), "mine".into()).expect("w");
    f.st.on_persist_error(PersistError {
        path: Some(p("a.md")),
        kind: PersistErrorKind::DriftDetected,
        message: "drift".into(),
    });
    fs::remove_file(f.dir.path().join("a.md")).expect("rm");
    f.st.resolve_conflict(&p("a.md"), Resolution::TakeTheirs)
        .expect("take");
    assert!(f.st.read_file(&p("a.md")).is_none());
    assert_eq!(f.st.dirty_summary().pending_writes, 0);
}

#[test]
fn reconcile_counts_conflicts_and_resolves_drift() {
    let mut f = fx();
    for n in ["a.md", "b.md", "clean.md", "gone.md"] {
        f.seed(n, "old");
    }
    for n in ["a.md", "b.md"] {
        f.st.write_file(&p(n), "mine".into()).expect("w");
        f.st.on_persist_error(PersistError {
            path: Some(p(n)),
            kind: PersistErrorKind::Cancelled,
            message: "x".into(),
        });
        external_edit(&f, n, "theirs");
    }
    external_edit(&f, "clean.md", "changed outside");
    fs::remove_file(f.dir.path().join("gone.md")).expect("rm");
    external_edit(&f, "added.md", "new file");
    fs::create_dir(f.dir.path().join("emptydir")).expect("mkdir");
    f.events();
    let report = f.st.reconcile().expect("reconcile");
    assert_eq!(report.conflicts, 2);
    assert_eq!(report.drift_resolved, 3, "reload + remove + create");
    assert_eq!(
        f.st.read_file(&p("clean.md")).as_deref(),
        Some("changed outside")
    );
    assert!(f.st.read_file(&p("gone.md")).is_none());
    assert!(f.st.read_file(&p("added.md")).is_some());
    assert!(f
        .st
        .tree()
        .iter()
        .any(|d| d.path == p("emptydir") && d.kind == EntryKind::Dir));
    assert!(f.events().contains(&DomainEvent::TreeChanged));
    // second pass: nothing new, conflicts still reported as current state
    let again = f.st.reconcile().expect("again");
    assert_eq!(again.drift_resolved, 0);
    assert_eq!(again.conflicts, 2);
    assert!(f.events().is_empty());
}

#[test]
fn reconcile_keeps_unsaved_new_files_in_the_tree() {
    let f = fx();
    f.st.create_dir(&p("d")).expect("dir");
    f.st.create_file(&p("d/new.md")).expect("file");
    f.st.reconcile().expect("reconcile");
    assert!(f.st.tree().iter().any(|d| d.path == p("d/new.md")));
    assert!(f.st.tree().iter().any(|d| d.path == p("d")));
    assert!(f.st.read_file(&p("d/new.md")).is_some());
}

#[test]
fn save_canvas_rules() {
    let mut f = fx();
    f.seed("c/a.md", "a");
    f.st.tree_upsert(crate::modules::paths::DirEntry {
        path: p("c"),
        kind: EntryKind::Dir,
        size: 0,
        modified: std::time::SystemTime::UNIX_EPOCH,
    });
    let lay = PieceLayout {
        x: 0.0,
        y: 0.0,
        w: 10.0,
        h: 10.0,
        collapsed: false,
        ignored: false,
    };
    let mut m = CanvasMeta::new(p("c"));
    m.pieces.insert(p("c/ghost.md"), lay);
    assert!(matches!(
        f.st.save_canvas(&p("c"), m),
        Err(MosaicError::InvalidMetadata { .. })
    ));
    assert!(
        f.st.get_canvas(&p("c")).is_none(),
        "rejected saves leave no trace"
    );

    let mut m = CanvasMeta::new(p("c"));
    m.pieces.insert(p("c/a.md"), lay);
    f.events();
    f.st.save_canvas(&p("c"), m.clone()).expect("save");
    let cmds = f.commands();
    assert!(
        matches!(&cmds[..], [PersistCommand::Write { path, .. }] if *path == p(&canvas_path("c")))
    );
    assert!(
        f.events().contains(&DomainEvent::TreeChanged),
        "metadata file is new"
    );
    assert_eq!(f.st.load_canvas(&p("c")).expect("load").pieces.len(), 1);

    // saving unchanged metadata does not re-queue anything
    f.st.save_canvas(&p("c"), m).expect("save again");
    assert!(f.commands().is_empty());

    assert!(matches!(
        f.st.load_canvas(&p("nope")),
        Err(MosaicError::NotFound { .. })
    ));
    assert!(f
        .st
        .save_canvas(&p("nope"), CanvasMeta::new(p("nope")))
        .is_err());
}

#[test]
fn invalid_canvas_populates_but_load_reports() {
    let f = fx();
    f.st.populate(vec![entry(&canvas_path("c"), "{not json")])
        .expect("populate tolerates");
    assert!(matches!(
        f.st.load_canvas(&p("c")),
        Err(MosaicError::InvalidMetadata { .. })
    ));
}

#[test]
fn create_canvas_makes_folder_and_metadata() {
    let mut f = fx();
    let meta = f.st.create_canvas(&p("book")).expect("create");
    assert!(meta.pieces.is_empty());
    let cmds = f.commands();
    assert!(matches!(cmds[0], PersistCommand::CreateDir { .. }));
    assert!(cmds.iter().any(
        |c| matches!(c, PersistCommand::Write { path, .. } if *path == p(&canvas_path("book")))
    ));
    assert!(matches!(
        f.st.create_canvas(&p("book")),
        Err(MosaicError::AlreadyExists { .. })
    ));
}

#[test]
fn retain_set_tree_uncommitted_and_listing() {
    let mut f = fx();
    f.st.populate(vec![entry("a.md", "a"), entry("d/b.md", "b")])
        .expect("populate");
    f.st.write_file(&p("a.md"), "dirty".into()).expect("w");
    f.events();
    let keep: HashSet<_> = [p("d/b.md")].into_iter().collect();
    f.st.retain_paths(&keep);
    assert!(f.st.read_file(&p("a.md")).is_none());
    assert_eq!(f.st.dirty_summary().pending_writes, 0);
    assert!(f.events().contains(&DomainEvent::DirtyChanged { count: 0 }));
    f.st.set_tree(vec![]);
    assert!(f.st.tree().is_empty());
    f.st.set_uncommitted(3);
    f.st.set_uncommitted(3);
    assert_eq!(
        f.events(),
        vec![DomainEvent::UncommittedChanged { count: 3 }]
    );
    f.st.set_uncommitted_status(3, true);
    assert_eq!(
        f.events(),
        vec![DomainEvent::UncommittedChanged { count: 3 }]
    );
}

#[test]
fn event_wire_format_matches_the_ts_contract() {
    let v = serde_json::to_value(DomainEvent::FileSaved { path: p("a.md") }).expect("v");
    assert_eq!(v, serde_json::json!({"type":"file_saved","path":"a.md"}));
    let v = serde_json::to_value(DomainEvent::ExternalChange {
        path: p("a.md"),
        kind: ExternalKind::Created,
    })
    .expect("v");
    assert_eq!(
        v,
        serde_json::json!({"type":"external_change","path":"a.md","kind":"Created"})
    );
    let v = serde_json::to_value(DomainEvent::Conflict {
        path: p("a.md"),
        kind: ConflictKind::DeletedExternally,
    })
    .expect("v");
    assert_eq!(
        v,
        serde_json::json!({"type":"conflict","path":"a.md","kind":"DeletedExternally"})
    );
    assert_eq!(
        serde_json::to_value(DomainEvent::DirtyChanged { count: 2 }).expect("v"),
        serde_json::json!({"type":"dirty_changed","count":2})
    );
    assert_eq!(
        serde_json::to_value(DomainEvent::UncommittedChanged { count: 1 }).expect("v"),
        serde_json::json!({"type":"uncommitted_changed","count":1})
    );
    assert_eq!(
        serde_json::to_value(DomainEvent::TreeChanged).expect("v"),
        serde_json::json!({"type":"tree_changed"})
    );
    let d = serde_json::to_value(DirtySummary {
        pending_writes: 1,
        in_flight: 2,
    })
    .expect("v");
    assert_eq!(d, serde_json::json!({"pending_writes":1,"in_flight":2}));
}

#[test]
fn app_files_are_loadable_and_other_json_is_not() {
    assert!(is_loadable_path(&layout::book_file()));
    assert!(is_loadable_path(&p(&canvas_path("chars"))));
    assert!(is_loadable_path(&p(&canvas_path(""))));
    assert!(is_loadable_path(&p("notes/a.md")));
    for other in [
        "book.json",
        "other.json",
        "chars/chars.json",
        ".mosaicplus/other.json",
        ".mosaicplus/notes.md",
    ] {
        assert!(!is_loadable_path(&p(other)), "{other}");
    }
}

#[test]
fn book_json_is_loaded_edited_and_saved_in_the_app_folder() {
    let mut f = fx();
    let book = ".mosaicplus/book.json";
    f.seed(book, r#"{"version":1}"#);
    assert_eq!(
        f.st.read_file(&p(book)).as_deref(),
        Some(r#"{"version":1}"#)
    );
    f.st.write_file(&p(book), r#"{"version":1,"readingOrder":[]}"#.into())
        .expect("write");
    assert!(matches!(&f.commands()[..], [PersistCommand::Write { path, .. }] if *path == p(book)));

    // appearing on disk behind our back is picked up by reconcile
    fs::write(f.dir.path().join("late-book.md"), "x").expect("w");
    external_edit(&f, book, "{}");
    let report = f.st.reconcile().expect("reconcile");
    assert!(report.drift_resolved >= 1);
}

#[test]
fn the_app_folder_is_hidden_from_the_author_tree() {
    let f = fx();
    f.seed("a.md", "a");
    f.seed(".mosaicplus/book.json", "{}");
    f.seed(&canvas_path("chars"), "{}");
    let all: Vec<String> = f.st.tree().iter().map(|d| d.path.to_string()).collect();
    assert_eq!(all, ["a.md"]);
    assert!(f
        .st
        .list_dir(&ProjectPath::root())
        .iter()
        .all(|d| d.path.to_string() == "a.md"));
    // ...but its files are still readable by path
    assert!(f.st.read_file(&layout::book_file()).is_some());
}

#[test]
fn authors_cannot_touch_the_app_folder() {
    let f = fx();
    f.seed(".mosaicplus/book.json", "{}");
    f.seed("a.md", "a");
    for bad in [
        ".mosaicplus",
        ".mosaicplus/book.json",
        ".mosaicplus/canvases",
    ] {
        assert!(f.st.delete(&p(bad)).is_err(), "delete {bad}");
        assert!(
            f.st.create_dir(&p(&format!("{bad}/x"))).is_err(),
            "mkdir {bad}"
        );
        assert!(
            f.st.rename(&p(bad), &p("moved")).is_err(),
            "rename from {bad}"
        );
        assert!(
            f.st.rename(&p("a.md"), &p(&format!("{bad}/a.md"))).is_err(),
            "rename into {bad}"
        );
    }
    assert!(f.st.read_file(&layout::book_file()).is_some());
}

#[test]
fn the_project_root_has_a_canvas_like_any_folder() {
    let mut f = fx();
    f.seed("a.md", "a");
    f.seed("notes/b.md", "b");
    let root = ProjectPath::root();
    assert!(matches!(
        f.st.load_canvas(&root),
        Err(MosaicError::NotFound { .. })
    ));

    let lay = PieceLayout {
        x: 1.0,
        y: 2.0,
        w: 10.0,
        h: 10.0,
        collapsed: false,
        ignored: false,
    };
    let mut meta = CanvasMeta::new(root.clone());
    meta.pieces.insert(p("a.md"), lay);
    meta.pieces.insert(p("notes"), lay);
    meta.connections.push(Connection {
        id: 1,
        from: p("a.md"),
        to: p("notes"),
        label: "x".into(),
    });
    f.st.save_canvas(&root, meta).expect("save root canvas");
    assert!(matches!(&f.commands()[..],
        [PersistCommand::Write { path, .. }] if *path == p(".mosaicplus/canvases/.canvas.json")));

    let back = f.st.load_canvas(&root).expect("load");
    assert_eq!(back.pieces.len(), 2);
    assert_eq!(back.connections.len(), 1);
    let json = f.st.read_file(&p(&canvas_path(""))).expect("json");
    assert!(
        json.contains("\"a.md\"") && !json.contains(".mosaicplus"),
        "paths are root-relative"
    );

    // pieces that do not exist are still rejected
    let mut bad = CanvasMeta::new(root.clone());
    bad.pieces.insert(p("ghost.md"), lay);
    assert!(matches!(
        f.st.save_canvas(&root, bad),
        Err(MosaicError::InvalidMetadata { .. })
    ));
}

#[test]
fn create_canvas_works_for_the_root_and_hidden_folders_have_none() {
    let f = fx();
    let meta =
        f.st.create_canvas(&ProjectPath::root())
            .expect("root canvas");
    assert!(meta.folder.is_root());
    assert!(matches!(
        f.st.create_canvas(&ProjectPath::root()),
        Err(MosaicError::AlreadyExists { .. })
    ));
    f.seed(".hidden/x.md", "x");
    assert!(f.st.create_canvas(&p(".hidden")).is_err());
}

#[test]
fn deleting_a_folder_deletes_its_canvases_but_not_its_parents() {
    let mut f = fx();
    f.seed("a/x.md", "x");
    f.seed("a/b/y.md", "y");
    for folder in ["a", "a/b"] {
        f.st.create_canvas(&p(folder)).ok();
    }
    f.st.create_canvas(&ProjectPath::root()).ok();
    f.commands();
    f.st.delete(&p("a")).expect("delete");
    assert!(f.st.get_canvas(&p("a")).is_none());
    assert!(f.st.get_canvas(&p("a/b")).is_none());
    assert!(f.st.read_file(&p(&canvas_path("a/b"))).is_none());
    assert!(
        f.st.read_file(&p(&canvas_path(""))).is_some(),
        "the root canvas stays"
    );
    let cmds = f.commands();
    assert!(matches!(&cmds[0], PersistCommand::Delete { path } if *path == p("a")));
    assert!(
        matches!(&cmds[1], PersistCommand::Delete { path } if *path == p(".mosaicplus/canvases/a"))
    );
}

#[test]
fn renaming_a_folder_keeps_nested_canvases_and_replaces_stale_ones() {
    let mut f = fx();
    f.seed("a/b/y.md", "y");
    f.st.create_canvas(&p("a")).expect("a");
    f.st.create_canvas(&p("a/b")).expect("a/b");
    // leftover data for a folder that no longer exists
    f.seed(&canvas_path("z"), r#"{"schemaVersion":1,"pieces":{},"connections":[],"viewState":{"panX":0,"panY":0,"zoom":1}}"#);
    f.commands();
    f.st.rename(&p("a"), &p("z")).expect("rename");
    assert!(f.st.read_file(&p(&canvas_path("z/b"))).is_some());
    assert!(f.st.read_file(&p(&canvas_path("a/b"))).is_none());
    assert!(f.st.get_canvas(&p("z/b")).is_some());
    let cmds = f.commands();
    assert!(
        matches!(&cmds[0], PersistCommand::Delete { path } if *path == p(".mosaicplus/canvases/z"))
    );
    assert!(
        matches!(&cmds[1], PersistCommand::Rename { from, to } if *from == p("a") && *to == p("z"))
    );
    assert!(matches!(&cmds[2], PersistCommand::Rename { from, to }
        if *from == p(".mosaicplus/canvases/a") && *to == p(".mosaicplus/canvases/z")));
}

#[test]
fn book_json_missing_is_not_found_then_creatable() {
    let f = fx();
    let book = layout::book_file();
    assert!(matches!(
        f.st.write_file(&book, "{}".into()),
        Err(MosaicError::NotFound { .. })
    ));
    f.st.create_file(&book).expect("create in the app folder");
    f.st.write_file(&book, "{}".into()).expect("then write");
    assert_eq!(f.st.read_file(&book).as_deref(), Some("{}"));
}
