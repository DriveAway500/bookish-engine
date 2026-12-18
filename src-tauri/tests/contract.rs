//! The frontend bridge (`src/backend/{types,commands}.ts`) is the contract; the
//! tests read those very files, so there is no copy that can go stale.
//! These tests fail if a Rust wire shape, enum value or command signature drifts.

use std::collections::BTreeSet;
use std::path::Path;

use mosaicplus_lib::modules::canvas::{diff_canvases, CanvasMeta, Connection, PieceLayout};
use mosaicplus_lib::modules::error::{ConflictKind, MosaicError};
use mosaicplus_lib::modules::export::{
    EdgeResolution, EdgeResolutionStatus, ExportReport, ExportWarning, ReadingOrderReport,
};
use mosaicplus_lib::modules::git::{
    Author, BlameLine, ChangeStatus, CommitId, CommitInfo, CompareRequest, DiffResult, FileDiff,
    Git2Backend, GitBackend, GitRemote, GitRemoteConfig, GitStatus, ObjectKind, PullReport,
    PushReport, RefKind,
};
use mosaicplus_lib::modules::paths::{EntryKind, ProjectPath};
use mosaicplus_lib::modules::persist::PersistErrorKind;
use mosaicplus_lib::modules::store::{DirtySummary, DomainEvent, ExternalKind, ReconcileReport};
use serde::Serialize;
use serde_json::Value;

const TYPES_TS: &str = include_str!("../../src/backend/types.ts");
const COMMANDS_TS: &str = include_str!("../../src/backend/commands.ts");

fn p(s: &str) -> ProjectPath {
    ProjectPath::new(s).expect("path")
}

fn strip_comments(line: &str) -> &str {
    let l = line.split("//").next().unwrap_or(line);
    l.trim_end()
}

/// `(required, optional)` field names of `export interface <name> { ... }`.
fn interface(name: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let head = format!("export interface {name} {{");
    let start = TYPES_TS
        .find(&head)
        .unwrap_or_else(|| panic!("interface {name} not in types.ts"));
    let body = &TYPES_TS[start + head.len()..];
    let end = body.find("\n}").expect("closing brace");
    let (mut req, mut opt) = (BTreeSet::new(), BTreeSet::new());
    for line in body[..end].lines() {
        let line = strip_comments(line).trim();
        if line.is_empty() || line.starts_with("/**") || line.starts_with('*') {
            continue;
        }
        if let Some((key, _)) = line.split_once(':') {
            let key = key.trim();
            match key.strip_suffix('?') {
                Some(k) => opt.insert(k.to_string()),
                None => req.insert(key.to_string()),
            };
        }
    }
    (req, opt)
}

/// All quoted literals of `export type <name> = ...;`.
fn union(name: &str) -> BTreeSet<String> {
    let head = format!("export type {name} =");
    let start = TYPES_TS
        .find(&head)
        .unwrap_or_else(|| panic!("type {name} not in types.ts"));
    let rest = &TYPES_TS[start + head.len()..];
    let end = rest.find(";\n").expect("semicolon");
    let mut out = BTreeSet::new();
    let mut it = rest[..end].split('"');
    it.next();
    while let Some(lit) = it.next() {
        out.insert(lit.to_string());
        it.next();
    }
    out
}

fn assert_shape(ts_name: &str, value: &impl Serialize) {
    let v = serde_json::to_value(value).expect("serialize");
    let obj = v
        .as_object()
        .unwrap_or_else(|| panic!("{ts_name} is not an object: {v}"));
    let keys: BTreeSet<String> = obj.keys().cloned().collect();
    let (req, opt) = interface(ts_name);
    let missing: Vec<_> = req.difference(&keys).collect();
    let extra: Vec<_> = keys
        .iter()
        .filter(|k| !req.contains(*k) && !opt.contains(*k))
        .collect();
    assert!(
        missing.is_empty(),
        "{ts_name}: missing keys {missing:?} in {v}"
    );
    assert!(
        extra.is_empty(),
        "{ts_name}: unexpected keys {extra:?} in {v}"
    );
}

fn as_str(v: &impl Serialize) -> String {
    match serde_json::to_value(v).expect("v") {
        Value::String(s) => s,
        other => panic!("expected string, got {other}"),
    }
}

fn layout() -> PieceLayout {
    PieceLayout {
        x: 1.0,
        y: 2.0,
        w: 3.0,
        h: 4.0,
        collapsed: false,
        ignored: false,
    }
}

fn author() -> Author {
    Author {
        name: "Ana".into(),
        email: "a@b.c".into(),
    }
}

fn commit() -> CommitInfo {
    CommitInfo {
        id: CommitId("abc".into()),
        short_id: "abc".into(),
        message: "m".into(),
        author: author(),
        timestamp: 1,
        parents: vec![CommitId("def".into())],
    }
}

#[test]
fn canvas_shapes() {
    let mut meta = CanvasMeta::new(p("c"));
    meta.pieces.insert(p("c/a.md"), layout());
    meta.connections.push(Connection {
        id: 1,
        from: p("c/a.md"),
        to: p("c/a.md"),
        label: "l".into(),
    });
    assert_shape("CanvasMeta", &meta);
    assert_shape("PieceLayout", &layout());
    assert_shape("ViewState", &meta.view_state);
    assert_shape("Connection", &meta.connections[0]);
    let mut other = meta.clone();
    other.pieces.insert(p("c/b.md"), layout());
    other
        .pieces
        .insert(p("c/a.md"), PieceLayout { x: 9.0, ..layout() });
    other.connections.clear();
    let d = diff_canvases(&meta, &other);
    assert_shape("CanvasDiff", &d);
    assert_shape("PieceMove", &d.moved[0]);
    assert!(
        serde_json::to_value(&d.moved[0]).expect("v")["from"].is_array(),
        "tuples are arrays"
    );
}

#[test]
fn git_shapes() {
    assert_shape("Author", &author());
    assert_shape("CommitInfo", &commit());
    assert_shape("GitStatus", &GitStatus::default());
    assert_shape(
        "GitRemote",
        &GitRemote {
            name: "origin".into(),
            url: "https://example.com/repo".into(),
            contains_credentials: false,
        },
    );
    assert_shape(
        "GitRemoteConfig",
        &GitRemoteConfig {
            remotes: vec![],
            explicit_default: None,
            effective_default: Some("origin".into()),
            default_is_valid: true,
        },
    );
    assert_shape(
        "PushReport",
        &PushReport {
            updated: true,
            commits_pushed: 1,
        },
    );
    assert_shape(
        "PullReport",
        &PullReport {
            updated: true,
            commits_pulled: 1,
            conflicts: vec![],
        },
    );
    assert_shape(
        "BlameLine",
        &BlameLine {
            line_number: 1,
            commit: CommitId("abc".into()),
            author: author(),
            timestamp: 1,
            content: "x".into(),
        },
    );
    let fd = FileDiff {
        path: p("a.md"),
        textual: String::new(),
        canvas: None,
    };
    assert_shape("FileDiff", &fd);
    assert_shape("DiffResult", &DiffResult { files: vec![fd] });
    assert!(
        serde_json::to_value(commit()).expect("v")["id"].is_string(),
        "CommitId is a plain string"
    );
}

#[test]
fn git_compare_shapes() {
    let dir = tempfile::tempdir().expect("tmp");
    let git = Git2Backend::new();
    git.open_or_init(dir.path()).expect("init");
    std::fs::write(dir.path().join("a.md"), "one\n").expect("a");
    git.commit("one", &author()).expect("commit");
    std::fs::write(dir.path().join("a.md"), "two\n").expect("a2");
    std::fs::write(dir.path().join("b.md"), "new\n").expect("b");

    // The TS request, with every field, must deserialize.
    let json =
        r#"{"base": "HEAD", "target": "@workdir", "merge_base": false, "include_ignored": false}"#;
    let request: CompareRequest = serde_json::from_str(json).expect("ts payload");
    let (req, opt) = interface("CompareRequest");
    for k in req.iter().chain(opt.iter()) {
        assert!(
            json.contains(&format!("\"{k}\"")),
            "payload misses TS field {k}"
        );
    }

    let c = git.compare(&request).expect("compare");
    assert_shape("Comparison", &c);
    assert_shape("ResolvedRef", &c.base);
    assert_shape("ResolvedRef", &c.target);
    assert_shape("TreeChange", &c.entries[0]);
    assert_shape("CompareSummary", &c.summary);
    assert!(!c.snapshot.is_empty());
    assert_shape("SnapshotEntry", &c.snapshot[0]);
    let f = git.compare_file(&request, &p("a.md")).expect("file");
    assert_shape("FileComparison", &f);
    let refs = git.refs().expect("refs");
    assert_shape("GitRefs", &refs);
    assert_shape("HeadInfo", &refs.head);
    assert_shape("RefInfo", &refs.branches[0]);

    let statuses = union("ChangeStatus");
    for s in [
        ChangeStatus::Added,
        ChangeStatus::Modified,
        ChangeStatus::Deleted,
        ChangeStatus::Renamed,
        ChangeStatus::TypeChanged,
        ChangeStatus::Untracked,
        ChangeStatus::Conflicted,
        ChangeStatus::Ignored,
        ChangeStatus::NoNetChange,
    ] {
        assert!(statuses.contains(&as_str(&s)), "{s:?}");
    }
    let kinds = union("ObjectKind");
    for k in [ObjectKind::File, ObjectKind::Symlink, ObjectKind::Submodule] {
        assert!(kinds.contains(&as_str(&k)), "{k:?}");
    }
    let refs_kinds = union("RefKind");
    for k in [
        RefKind::Commit,
        RefKind::EmptyTree,
        RefKind::Index,
        RefKind::WorkingTree,
    ] {
        assert!(refs_kinds.contains(&as_str(&k)), "{k:?}");
    }
    for (name, token) in [
        ("REF_EMPTY_TREE", "@empty"),
        ("REF_INDEX", "@index"),
        ("REF_WORKING_TREE", "@workdir"),
    ] {
        assert!(
            TYPES_TS.contains(&format!("export const {name} = \"{token}\"")),
            "{name} drifted from the backend token"
        );
    }
}

#[test]
fn project_and_export_shapes() {
    assert_shape(
        "DirtySummary",
        &DirtySummary {
            pending_writes: 1,
            in_flight: 2,
        },
    );
    assert_shape(
        "ReconcileReport",
        &ReconcileReport {
            scanned: 1,
            drift_resolved: 2,
            conflicts: 3,
        },
    );
    assert_shape(
        "ExportReport",
        &ExportReport {
            documents: 1,
            assets: 0,
            total_bytes: 2,
            warnings: vec![],
        },
    );
    assert_shape(
        "ReadingOrderReport",
        &ReadingOrderReport {
            paths: vec![p("a.md")],
            warnings: vec![],
            edge_resolutions: vec![EdgeResolution {
                connection_id: 1,
                status: EdgeResolutionStatus::Overridden,
                reason: Some("cycle_resolution".into()),
            }],
        },
    );
    assert_shape(
        "EdgeResolution",
        &EdgeResolution {
            connection_id: 1,
            status: EdgeResolutionStatus::Respected,
            reason: None,
        },
    );
}

#[test]
fn import_shapes_and_ignored_flag() {
    use mosaicplus_lib::modules::project::{
        ImportKind, ImportReport, ImportSkip, ImportedFile, UnresolvedReference,
    };
    let report = ImportReport {
        imported: vec![ImportedFile {
            source: "/x/a.png".into(),
            path: p("a.png"),
            kind: ImportKind::Asset,
        }],
        skipped: vec![ImportSkip {
            source: "/x/b".into(),
            reason: "no".into(),
        }],
        unresolved: vec![UnresolvedReference {
            document: p("a.md"),
            reference: "x.png".into(),
        }],
        rewritten_references: 2,
    };
    assert_shape("ImportReport", &report);
    assert_shape("ImportedFile", &report.imported[0]);
    assert_shape("ImportSkip", &report.skipped[0]);
    assert_shape("UnresolvedReference", &report.unresolved[0]);
    let kind = union("ImportKind");
    for k in [ImportKind::Image, ImportKind::Markdown, ImportKind::Asset] {
        assert!(kind.contains(&as_str(&k)), "{k:?}");
    }
    // `ignored` is declared in TS and only written when true.
    let mut l = layout();
    assert!(serde_json::to_value(l).expect("v").get("ignored").is_none());
    l.ignored = true;
    assert_eq!(serde_json::to_value(l).expect("v")["ignored"], true);
    assert_shape("PieceLayout", &l);
}

#[test]
fn event_shapes_and_type_tags() {
    let cases: Vec<(&str, &str, DomainEvent)> = vec![
        (
            "FileSavedEvent",
            "file_saved",
            DomainEvent::FileSaved { path: p("a.md") },
        ),
        (
            "FileSaveFailedEvent",
            "save_failed",
            DomainEvent::SaveFailed {
                path: None,
                kind: PersistErrorKind::WriteFailed,
                message: "m".into(),
            },
        ),
        (
            "ExternalChangeEvent",
            "external_change",
            DomainEvent::ExternalChange {
                path: p("a.md"),
                kind: ExternalKind::Modified,
            },
        ),
        (
            "FileConflictEvent",
            "conflict",
            DomainEvent::Conflict {
                path: p("a.md"),
                kind: ConflictKind::DirtyVsExternal,
            },
        ),
        (
            "DirtyChangedEvent",
            "dirty_changed",
            DomainEvent::DirtyChanged { count: 1 },
        ),
        (
            "UncommittedChangedEvent",
            "uncommitted_changed",
            DomainEvent::UncommittedChanged { count: 1 },
        ),
        ("TreeChangedEvent", "tree_changed", DomainEvent::TreeChanged),
    ];
    for (ts, tag, ev) in cases {
        assert_shape(ts, &ev);
        assert_eq!(serde_json::to_value(&ev).expect("v")["type"], tag, "{ts}");
        assert!(
            TYPES_TS.contains(&format!("type: \"{tag}\"")),
            "{tag} missing in types.ts"
        );
    }
}

#[test]
fn enum_values_are_covered_by_the_ts_unions() {
    let conflict = union("ConflictKind");
    for k in [
        ConflictKind::DirtyVsExternal,
        ConflictKind::DeletedExternally,
    ] {
        assert!(conflict.contains(&as_str(&k)));
    }
    let external = union("ExternalKind");
    for k in [
        ExternalKind::Modified,
        ExternalKind::Created,
        ExternalKind::Removed,
    ] {
        assert!(external.contains(&as_str(&k)));
    }
    let entry = union("EntryKind");
    for k in [EntryKind::File, EntryKind::Dir] {
        assert!(entry.contains(&as_str(&k)));
    }
    let save = union("SaveFailureKind");
    for k in [
        PersistErrorKind::WriteFailed,
        PersistErrorKind::DriftDetected,
        PersistErrorKind::OperationFailed,
        PersistErrorKind::Cancelled,
    ] {
        assert!(save.contains(&as_str(&k)), "{k:?}");
    }
    let warnings = ExportWarning::MissingDocument { path: p("a.md") };
    let kinds: Vec<Value> = [
        warnings,
        ExportWarning::EmptyCanvas { path: p("a") },
        ExportWarning::SkippedNonMarkdown { path: p("a.txt") },
        ExportWarning::CycleBroken { path: p("a.md") },
        ExportWarning::Branch {
            path: p("a.md"),
            targets: vec![p("b.md"), p("c.md")],
        },
        ExportWarning::Merge {
            path: p("c.md"),
            sources: vec![p("a.md"), p("b.md")],
        },
        ExportWarning::DisconnectedComponents {
            roots: vec![p("a.md"), p("x.md")],
        },
        ExportWarning::MissingImage { path: p("a.png") },
        ExportWarning::UnresolvedImage {
            path: p("a.md"),
            reference: "x.png".into(),
        },
        ExportWarning::AssetOverwritten {
            file_name: "a.png".into(),
        },
        ExportWarning::ImageNotEmbedded { path: p("a.webp") },
    ]
    .iter()
    .map(|w| serde_json::to_value(w).expect("v"))
    .collect();
    for k in kinds {
        let tag = k["kind"].as_str().expect("kind");
        assert!(
            TYPES_TS.contains(&format!("kind: \"{tag}\"")),
            "warning {tag} missing in types.ts"
        );
    }
}

#[test]
fn every_error_code_is_known_to_the_frontend() {
    let codes = union("MosaicErrorCode");
    let errors = [
        MosaicError::io_from(None, std::io::Error::from(std::io::ErrorKind::NotFound)),
        MosaicError::InvalidPath { reason: "r".into() },
        MosaicError::InvalidMetadata {
            folder: "f".into(),
            reason: "r".into(),
        },
        MosaicError::not_found("p"),
        MosaicError::AlreadyExists { path: "p".into() },
        MosaicError::Unsupported { reason: "r".into() },
        MosaicError::git("op", "m"),
        MosaicError::Conflict {
            path: "p".into(),
            kind: ConflictKind::DirtyVsExternal,
        },
        MosaicError::NotAProject { path: "p".into() },
        MosaicError::NoProjectOpen,
        MosaicError::AuthRequired {
            remote: "origin".into(),
        },
        MosaicError::Export { reason: "r".into() },
        MosaicError::internal("m"),
    ];
    for e in &errors {
        assert!(
            codes.contains(e.code()),
            "{} is not in MosaicErrorCode",
            e.code()
        );
        assert_shape("MosaicErrorPayload", e);
    }
    assert_eq!(
        codes.len(),
        errors.len(),
        "TS declares a code Rust never produces"
    );
}

fn camel_to_snake(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_uppercase() {
            out.push('_');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// `(command, args)` of every `invokeBackend("cmd", { ... })` in commands.ts.
fn ts_invocations() -> Vec<(String, BTreeSet<String>)> {
    let mut out = Vec::new();
    let mut rest = COMMANDS_TS;
    while let Some(i) = rest.find("invokeBackend(\"") {
        rest = &rest[i + "invokeBackend(\"".len()..];
        let end = rest.find('"').expect("quote");
        let cmd = rest[..end].to_string();
        let after = &rest[end + 1..];
        let mut args = BTreeSet::new();
        let call_end = after.find(");").expect("call end");
        let call = &after[..call_end];
        if let Some(open) = call.find('{') {
            let close = call.rfind('}').expect("close");
            let mut depth = 0;
            let mut current = String::new();
            let mut parts = Vec::new();
            for ch in call[open + 1..close].chars() {
                match ch {
                    '{' | '(' | '[' => depth += 1,
                    '}' | ')' | ']' => depth -= 1,
                    _ => {}
                }
                if ch == ',' && depth == 0 {
                    parts.push(std::mem::take(&mut current));
                } else {
                    current.push(ch);
                }
            }
            parts.push(current);
            for part in parts {
                let key = part.split(':').next().unwrap_or("").trim();
                if !key.is_empty() {
                    args.insert(camel_to_snake(key));
                }
            }
        }
        out.push((cmd, args));
        rest = after;
    }
    out
}

fn read_src(rel: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/modules")
            .join(rel),
    )
    .expect("read src")
}

#[test]
fn every_frontend_command_exists_with_matching_argument_names() {
    let registry = read_src("ipc/mod.rs");
    let sources: String = ["project", "files", "canvas", "git", "export", "assets"]
        .iter()
        .map(|f| read_src(&format!("ipc/commands/{f}.rs")))
        .collect::<Vec<_>>()
        .join("\n");
    let calls = ts_invocations();
    assert!(calls.len() >= 30, "parsed only {} invocations", calls.len());
    for (cmd, args) in calls {
        assert!(
            registry.contains(&format!("::{cmd},")),
            "{cmd} is not registered in generate_handler!"
        );
        let sig_start = ["(", "<"]
            .iter()
            .find_map(|c| sources.find(&format!("pub async fn {cmd}{c}")))
            .unwrap_or_else(|| panic!("no Rust command named {cmd}"));
        let sig = &sources[sig_start..];
        let sig = &sig[sig.find('(').expect("(") + 1..];
        let sig = &sig[..sig.find(") ->").expect(") ->")];
        let rust_args: BTreeSet<String> = sig
            .split(',')
            .filter_map(|a| a.split(':').next())
            .map(str::trim)
            .filter(|a| !a.is_empty() && *a != "app" && *a != "state")
            .map(str::to_string)
            .collect();
        assert_eq!(
            rust_args, args,
            "argument names of {cmd} differ between Rust and commands.ts"
        );
    }
}

#[test]
fn ts_export_options_deserialize_and_dto_shapes() {
    use mosaicplus_lib::modules::export::ExportFormat;
    use mosaicplus_lib::modules::ipc::dto::{DirEntryDto, ExportOptionsDto, ProjectInfoDto};
    use mosaicplus_lib::modules::paths::DirEntry;
    use mosaicplus_lib::modules::project::ProjectInfo;

    // Every field of the TS ExportOptions at once (including the optional ones).
    let json = r#"{
        "source": {"type": "folder", "folder": "book"},
        "include_toc": true,
        "number_chapters": true,
        "ordering": "alphabetical",
        "output": "/tmp/out.md"
    }"#;
    let dto: ExportOptionsDto = serde_json::from_str(json).expect("ts payload");
    assert!(dto.into_options(ExportFormat::Markdown).is_ok());
    let (req, opt) = interface("ExportOptions");
    for k in req.iter().chain(opt.iter()) {
        assert!(
            json.contains(&format!("\"{k}\"")),
            "test payload misses TS field {k}"
        );
    }

    let entry = DirEntry {
        path: p("a.md"),
        kind: EntryKind::File,
        size: 1,
        modified: std::time::UNIX_EPOCH,
    };
    assert_shape("DirEntryDto", &DirEntryDto::from(&entry));
    let info = ProjectInfo {
        path: "/x".into(),
        name: "x".into(),
        branch: None,
        tree: vec![entry],
        dirty: DirtySummary {
            pending_writes: 0,
            in_flight: 0,
        },
    };
    assert_shape("ProjectInfo", &ProjectInfoDto::from(info));
}

#[test]
fn frontend_and_backend_agree_on_the_app_folder_layout() {
    use mosaicplus_lib::modules::paths::layout;
    const PATHS_TS: &str = include_str!("../../src/lib/paths.ts");

    assert!(
        PATHS_TS.contains(&format!("export const APP_DIR = \"{}\";", layout::APP_DIR)),
        "APP_DIR in src/lib/paths.ts must be {}",
        layout::APP_DIR
    );
    assert!(PATHS_TS.contains("export const BOOK_FILE = `${APP_DIR}/book.json`;"));
    assert_eq!(
        layout::book_file().to_string(),
        format!("{}/book.json", layout::APP_DIR)
    );

    // `canvasFilePath` in TypeScript mirrors `layout::canvas_file` for the root and for folders.
    assert!(PATHS_TS.contains("`${APP_DIR}/canvases/${folder}/.canvas.json`"));
    assert!(PATHS_TS.contains("`${APP_DIR}/canvases/.canvas.json`"));
    let root = layout::canvas_file(&ProjectPath::root()).expect("root");
    assert_eq!(root.to_string(), ".mosaicplus/canvases/.canvas.json");
    let nested = layout::canvas_file(&ProjectPath::new("a/b").expect("path")).expect("nested");
    assert_eq!(nested.to_string(), ".mosaicplus/canvases/a/b/.canvas.json");
}
