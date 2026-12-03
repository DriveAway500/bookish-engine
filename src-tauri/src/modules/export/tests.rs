use std::sync::Arc;

use tokio::sync::{broadcast, mpsc};

use super::markdown::{parse_heading, render as md_render, slugify};
use super::*;
use crate::modules::canvas::{CanvasMeta, Connection, PieceLayout};
use crate::modules::fs::{hash_bytes, Encoding};
use crate::modules::store::PopulatedEntry;

fn p(s: &str) -> ProjectPath {
    ProjectPath::new(s).expect("path")
}

fn state() -> (
    Arc<ProjectState>,
    mpsc::Receiver<crate::modules::persist::PersistCommand>,
) {
    let (tx, rx) = mpsc::channel(64);
    let (etx, _) = broadcast::channel(16);
    (ProjectState::new("/not/used".into(), tx, etx), rx)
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

fn lay(x: f64, y: f64) -> PieceLayout {
    PieceLayout {
        x,
        y,
        w: 10.0,
        h: 10.0,
        collapsed: false,
    }
}

fn conn(id: u64, from: &str, to: &str) -> Connection {
    Connection {
        id,
        from: p(from),
        to: p(to),
        label: String::new(),
    }
}

/// Loads docs and a canvas into the store.
fn canvas_state(
    folder: &str,
    pieces: &[(&str, f64, f64, &str)],
    conns: &[(u64, &str, &str)],
) -> (
    Arc<ProjectState>,
    mpsc::Receiver<crate::modules::persist::PersistCommand>,
) {
    let (st, rx) = state();
    let mut meta = CanvasMeta::new(p(folder));
    let mut entries = Vec::new();
    for (name, x, y, content) in pieces {
        let path = format!("{folder}/{name}");
        meta.pieces.insert(p(&path), lay(*x, *y));
        if name.ends_with(".md") && !content.is_empty() {
            entries.push(entry(&path, content));
        }
    }
    for (id, a, b) in conns {
        meta.connections.push(conn(
            *id,
            &format!("{folder}/{a}"),
            &format!("{folder}/{b}"),
        ));
    }
    let json = String::from_utf8(meta.to_json().expect("json")).expect("utf8");
    entries.push(entry(&format!("{folder}/{folder}.json"), &json));
    st.populate(entries).expect("populate");
    (st, rx)
}

fn names(v: &[ProjectPath]) -> Vec<String> {
    v.iter().map(|p| p.file_name().to_string()).collect()
}

fn order(st: &ProjectState, o: ExportOrdering) -> (Vec<ProjectPath>, Vec<ExportWarning>) {
    resolve_order(st, &ExportSource::Folder(p("c")), o).expect("order")
}

#[test]
fn spatial_and_alphabetical_order() {
    let (st, _rx) = canvas_state(
        "c",
        &[
            ("z.md", 0.0, 0.0, "z"),
            ("a.md", 500.0, 0.0, "a"),
            ("m.md", 0.0, 100.0, "m"),
            ("b.md", 10.0, 0.0, "b"),
        ],
        &[],
    );
    let (sp, w) = order(&st, ExportOrdering::Spatial);
    assert_eq!(names(&sp), ["z.md", "b.md", "a.md", "m.md"]);
    assert!(w.is_empty());
    let (al, _) = order(&st, ExportOrdering::Alphabetical);
    assert_eq!(names(&al), ["a.md", "b.md", "m.md", "z.md"]);
}

#[test]
fn connections_follow_arrows_and_break_ties_by_position() {
    // Positions say c, b, a; the arrows say a → b → c.
    let (st, _rx) = canvas_state(
        "c",
        &[
            ("a.md", 300.0, 0.0, "a"),
            ("b.md", 200.0, 0.0, "b"),
            ("c.md", 100.0, 0.0, "c"),
        ],
        &[(1, "a.md", "b.md"), (2, "b.md", "c.md")],
    );
    let (o, w) = order(&st, ExportOrdering::Connections);
    assert_eq!(names(&o), ["a.md", "b.md", "c.md"]);
    assert!(w.is_empty());
}

#[test]
fn folder_graphs_resolve_independently() {
    let (st, _rx) = state();
    let mut entries = Vec::new();
    for (folder, first, second) in [
        ("books/a", "a-start.md", "a-end.md"),
        ("books/b", "b-start.md", "b-end.md"),
    ] {
        let mut meta = CanvasMeta::new(p(folder));
        meta.pieces
            .insert(p(&format!("{folder}/{first}")), lay(100.0, 0.0));
        meta.pieces
            .insert(p(&format!("{folder}/{second}")), lay(0.0, 0.0));
        meta.connections.push(conn(
            1,
            &format!("{folder}/{first}"),
            &format!("{folder}/{second}"),
        ));
        entries.push(entry(&format!("{folder}/{first}"), "start"));
        entries.push(entry(&format!("{folder}/{second}"), "end"));
        let json = String::from_utf8(meta.to_json().expect("canvas json")).expect("utf8");
        let basename = folder.rsplit('/').next().expect("folder name");
        entries.push(entry(&format!("{folder}/{basename}.json"), &json));
    }
    st.populate(entries).expect("populate project");

    let (a_order, a_warnings) = resolve_order(
        &st,
        &ExportSource::Folder(p("books/a")),
        ExportOrdering::Connections,
    )
    .expect("first graph order");
    let (b_order, b_warnings) = resolve_order(
        &st,
        &ExportSource::Folder(p("books/b")),
        ExportOrdering::Connections,
    )
    .expect("second graph order");

    assert_eq!(names(&a_order), ["a-start.md", "a-end.md"]);
    assert_eq!(names(&b_order), ["b-start.md", "b-end.md"]);
    assert!(a_order
        .iter()
        .all(|path| path.to_string_lossy().starts_with("books/a/")));
    assert!(b_order
        .iter()
        .all(|path| path.to_string_lossy().starts_with("books/b/")));
    assert!(a_warnings.is_empty() && b_warnings.is_empty());
}

#[test]
fn disconnected_components_and_branches_are_deterministic() {
    let (st, _rx) = canvas_state(
        "c",
        &[
            ("root.md", 0.0, 0.0, "r"),
            ("left.md", 0.0, 100.0, "l"),
            ("right.md", 50.0, 100.0, "r"),
            ("island.md", 0.0, 500.0, "i"),
        ],
        &[(1, "root.md", "right.md"), (2, "root.md", "left.md")],
    );
    let (o1, _) = order(&st, ExportOrdering::Connections);
    let (o2, _) = order(&st, ExportOrdering::Connections);
    assert_eq!(o1, o2);
    assert_eq!(names(&o1), ["root.md", "left.md", "right.md", "island.md"]);
}

#[test]
fn cycles_are_broken_at_smallest_position_and_reported() {
    let (st, _rx) = canvas_state(
        "c",
        &[
            ("a.md", 100.0, 0.0, "a"),
            ("b.md", 0.0, 0.0, "b"),
            ("c.md", 0.0, 50.0, "c"),
        ],
        &[(1, "a.md", "b.md"), (2, "b.md", "a.md")],
    );
    let (o, w) = order(&st, ExportOrdering::Connections);
    assert_eq!(o.len(), 3);
    assert_eq!(w, vec![ExportWarning::CycleBroken { path: p("c/b.md") }]);
    assert_eq!(
        names(&o),
        ["c.md", "b.md", "a.md"],
        "free piece first, then the cycle cut at b"
    );
}

#[test]
fn warnings_for_missing_empty_and_non_markdown() {
    let (st, _rx) = canvas_state(
        "c",
        &[
            ("ok.md", 0.0, 0.0, "ok"),
            ("notes.txt", 0.0, 10.0, ""),
            ("ghost.md", 0.0, 20.0, ""),
        ],
        &[],
    );
    let (o, w) = order(&st, ExportOrdering::Spatial);
    assert_eq!(names(&o), ["ok.md"]);
    assert!(w.contains(&ExportWarning::SkippedNonMarkdown {
        path: p("c/notes.txt")
    }));
    assert!(w.contains(&ExportWarning::MissingDocument {
        path: p("c/ghost.md")
    }));

    let (st, _rx) = canvas_state("c", &[("notes.txt", 0.0, 0.0, "")], &[]);
    let (o, w) = order(&st, ExportOrdering::Spatial);
    assert!(o.is_empty());
    assert!(w.contains(&ExportWarning::EmptyCanvas { path: p("c") }));

    let (st, _rx) = state();
    assert!(resolve_order(
        &st,
        &ExportSource::Folder(p("nope")),
        ExportOrdering::Spatial
    )
    .is_err());
}

#[test]
fn explicit_order_is_kept_with_missing_warnings() {
    let (st, _rx) = state();
    st.populate(vec![entry("b.md", "b"), entry("a.md", "a")])
        .expect("populate");
    let src = ExportSource::ExplicitOrder(vec![p("b.md"), p("nope.md"), p("a.md")]);
    let (o, w) = resolve_order(&st, &src, ExportOrdering::Alphabetical).expect("order");
    assert_eq!(names(&o), ["b.md", "a.md"]);
    assert_eq!(
        w,
        vec![ExportWarning::MissingDocument { path: p("nope.md") }]
    );
}

#[test]
fn heading_parser_and_slugs() {
    assert_eq!(parse_heading("# Title"), Some((1, "Title".into())));
    assert_eq!(parse_heading("### Sub ###"), Some((3, "Sub".into())));
    assert_eq!(parse_heading("#NoSpace"), None);
    assert_eq!(parse_heading("    # code"), None);
    assert_eq!(parse_heading("####### seven"), None);
    assert_eq!(
        slugify("Hello, World! It's A_Test"),
        "hello-world-its-a_test"
    );
    assert_eq!(slugify("Capítulo Um"), "capítulo-um");
}

fn docs(items: &[(&str, &str)]) -> Vec<(ProjectPath, String)> {
    items
        .iter()
        .map(|(n, c)| (p(n), (*c).to_string()))
        .collect()
}

#[test]
fn markdown_joins_with_separator_and_normalizes_line_endings() {
    let out = md_render(
        &docs(&[("a.md", "# A\r\ntext\r\n"), ("b.md", "# B\n")]),
        false,
        false,
    );
    assert_eq!(out, "# A\ntext\n\n---\n\n# B\n");
}

#[test]
fn chapter_numbering_skips_code_fences_and_lower_levels() {
    let a = "# Intro\n\n```md\n# not a heading\n```\n\n## Sub\n\n~~~\n# also not\n~~~\n";
    let b = "# Second\n";
    let out = md_render(&docs(&[("a.md", a), ("b.md", b)]), false, true);
    assert!(out.contains("# Chapter 1: Intro"));
    assert!(out.contains("# Chapter 2: Second"));
    assert!(out.contains("\n# not a heading\n"));
    assert!(out.contains("\n# also not\n"));
    assert!(out.contains("\n## Sub\n"));
    assert_eq!(out.matches("Chapter").count(), 2);
}

#[test]
fn toc_anchors_deduplicate_like_github() {
    let a = "# Intro\n\ntext\n";
    let b = "# Intro\n\nmore\n";
    let c = "no heading here\n";
    let out = md_render(
        &docs(&[("a.md", a), ("b.md", b), ("scene-three.md", c)]),
        true,
        false,
    );
    assert!(out.starts_with("## Table of Contents\n"));
    assert!(out.contains("- [Intro](#intro)\n"));
    assert!(out.contains("- [Intro](#intro-1)\n"));
    assert!(
        out.contains("- scene-three\n"),
        "stem-only entries have no anchor"
    );
    // numbering is reflected in the TOC titles and slugs
    let out = md_render(&docs(&[("a.md", a)]), true, true);
    assert!(out.contains("- [Chapter 1: Intro](#chapter-1-intro)\n"));
}

#[test]
fn toc_slugs_count_every_heading_not_only_first_ones() {
    let a = "# Start\n\n## Notes\n";
    let b = "# Notes\n";
    let out = md_render(&docs(&[("a.md", a), ("b.md", b)]), true, false);
    assert!(
        out.contains("- [Notes](#notes-1)\n"),
        "second `Notes` heading becomes notes-1: {out}"
    );
}

fn options(source: ExportSource, format: ExportFormat, output: PathBuf) -> ExportOptions {
    ExportOptions {
        source,
        format,
        ordering: ExportOrdering::Spatial,
        include_toc: false,
        number_chapters: false,
        output,
    }
}

#[test]
fn export_markdown_uses_unsaved_memory_and_reports_counts() {
    let (st, _rx) = canvas_state(
        "c",
        &[("a.md", 0.0, 0.0, "# A\nold"), ("b.md", 0.0, 10.0, "# B\n")],
        &[],
    );
    st.write_file(&p("c/a.md"), "# A\nunsaved edit".into())
        .expect("edit");
    let dir = tempfile::tempdir().expect("tmp");
    let out = dir.path().join("out/book.md");
    let report = export(
        &st,
        &options(
            ExportSource::Folder(p("c")),
            ExportFormat::Markdown,
            out.clone(),
        ),
    )
    .expect("export");
    let text = std::fs::read_to_string(&out).expect("read");
    assert!(text.contains("unsaved edit") && !text.contains("old"));
    assert_eq!(report.documents, 2);
    assert_eq!(report.total_bytes, text.len() as u64);
    assert!(report.warnings.is_empty());
    assert!(
        std::fs::read_dir(out.parent().expect("p"))
            .expect("ls")
            .count()
            == 1,
        "no temp file left"
    );
}

#[test]
fn export_rejects_bad_outputs_and_empty_selection() {
    let (st, _rx) = state();
    st.populate(vec![entry("a.md", "x")]).expect("populate");
    let src = ExportSource::ExplicitOrder(vec![p("a.md")]);
    let rel = options(
        src.clone(),
        ExportFormat::Markdown,
        PathBuf::from("relative.md"),
    );
    assert!(matches!(export(&st, &rel), Err(MosaicError::Export { .. })));
    let git = options(
        src.clone(),
        ExportFormat::Markdown,
        PathBuf::from("/tmp/x/.git/out.md"),
    );
    assert!(matches!(export(&st, &git), Err(MosaicError::Export { .. })));
    let none = options(
        ExportSource::ExplicitOrder(vec![p("zz.md")]),
        ExportFormat::Markdown,
        PathBuf::from("/tmp/mosaic-none.md"),
    );
    assert!(matches!(
        export(&st, &none),
        Err(MosaicError::Export { .. })
    ));
}

const SAMPLE: &str = "# Intro\n\nSome *emphasis*, **strong** and `code`.\n\n- one\n- two\n\n1. first\n2. second\n\n> quoted text\n\n---\n\n```\n# in code\n```\n";

#[test]
fn export_docx_is_a_valid_document_without_literal_markdown() {
    let (st, _rx) = state();
    st.populate(vec![
        entry("a.md", SAMPLE),
        entry("b.md", "# Second\n\nbody\n"),
    ])
    .expect("populate");
    let dir = tempfile::tempdir().expect("tmp");
    let out = dir.path().join("book.docx");
    let mut o = options(
        ExportSource::ExplicitOrder(vec![p("a.md"), p("b.md")]),
        ExportFormat::Docx,
        out.clone(),
    );
    o.include_toc = true;
    o.number_chapters = true;
    let report = export(&st, &o).expect("export");
    let bytes = std::fs::read(&out).expect("read");
    assert_eq!(&bytes[..4], b"PK\x03\x04");
    assert_eq!(report.total_bytes, bytes.len() as u64);
    assert_eq!(report.documents, 2);
    let doc = docx_rs::read_docx(&bytes).expect("re-reads with docx_rs");
    let json = doc.json();
    assert!(json.contains("Chapter 1: Intro"));
    assert!(json.contains("Chapter 2: Second"));
    assert!(json.contains("Contents"));
    assert!(json.contains("emphasis") && json.contains("quoted text"));
    assert!(json.contains("Heading1"));
    assert!(
        !json.contains("\"text\":\"# "),
        "headings must not keep their literal #"
    );
    assert!(
        !json.contains("**strong**") && !json.contains("*emphasis*") && !json.contains("`code`")
    );
    assert!(
        json.contains("# in code"),
        "code block content is kept verbatim"
    );
}

#[test]
fn export_wire_format_of_warnings() {
    let v = serde_json::to_value(ExportWarning::MissingDocument { path: p("a.md") }).expect("v");
    assert_eq!(
        v,
        serde_json::json!({"kind":"missing_document","path":"a.md"})
    );
    let v = serde_json::to_value(ExportWarning::CycleBroken { path: p("a.md") }).expect("v");
    assert_eq!(v, serde_json::json!({"kind":"cycle_broken","path":"a.md"}));
    let r = ExportReport {
        documents: 1,
        total_bytes: 2,
        warnings: vec![],
    };
    assert_eq!(
        serde_json::to_value(r).expect("v"),
        serde_json::json!({"documents":1,"total_bytes":2,"warnings":[]})
    );
}
