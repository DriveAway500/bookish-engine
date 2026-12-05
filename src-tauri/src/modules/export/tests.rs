use std::sync::Arc;

use tokio::sync::{broadcast, mpsc};

use super::markdown::{parse_heading, render as md_render, slugify};
use super::*;
use crate::modules::canvas::{CanvasMeta, Connection, PieceLayout};
use crate::modules::fs::{hash_bytes, Encoding};
use crate::modules::paths::{layout, DirEntry, EntryKind};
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

fn dir(path: &str) -> DirEntry {
    DirEntry {
        path: p(path),
        kind: EntryKind::Dir,
        size: 0,
        modified: std::time::SystemTime::UNIX_EPOCH,
    }
}

fn add_directories(state: &ProjectState, paths: &[&str]) {
    let mut tree = state.tree();
    tree.extend(paths.iter().map(|path| dir(path)));
    state.set_tree(tree);
}

fn conn(id: u64, from: &str, to: &str) -> Connection {
    Connection {
        id,
        from: p(from),
        to: p(to),
        label: String::new(),
    }
}

/// Store entry holding the canvas file of `folder` (empty for the root).
fn canvas_entry(folder: &str, meta: &CanvasMeta) -> PopulatedEntry {
    let folder = if folder.is_empty() { ProjectPath::root() } else { p(folder) };
    let json = String::from_utf8(meta.to_json().expect("json")).expect("utf8");
    let mut e = entry("x", &json);
    e.path = layout::canvas_file(&folder).expect("canvas file");
    e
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
        if name.ends_with(".md") {
            if !content.is_empty() {
                entries.push(entry(&path, content));
            }
        } else {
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
    entries.push(canvas_entry(folder, &meta));
    st.populate(entries).expect("populate");
    add_directories(&st, &[folder]);
    (st, rx)
}

fn names(v: &[ProjectPath]) -> Vec<String> {
    v.iter().map(|p| p.file_name().to_string()).collect()
}

fn order(st: &ProjectState, o: ExportOrdering) -> (Vec<ProjectPath>, Vec<ExportWarning>) {
    resolve_order(st, &ExportSource::Folder(p("c")), o).expect("order")
}

fn reading_flow(st: &ProjectState) -> ReadingOrderReport {
    resolve_reading_flow(st, &p("c")).expect("reading flow")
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
fn reading_flow_includes_isolated_pieces_as_independent_components() {
    let (st, _rx) = canvas_state(
        "c",
        &[
            ("untitled.md", -160.0, 74.0, "start"),
            ("untitled2.md", 237.0, 272.0, "middle"),
            ("untitled-3.md", -128.0, 573.0, "end"),
            ("untitled-2.md", 314.0, -149.0, "island"),
        ],
        &[
            (1, "untitled.md", "untitled2.md"),
            (2, "untitled.md", "untitled2.md"),
            (3, "untitled2.md", "untitled-3.md"),
        ],
    );
    let report = reading_flow(&st);
    assert_eq!(
        names(&report.paths),
        ["untitled-2.md", "untitled.md", "untitled2.md", "untitled-3.md"]
    );
    assert!(report.warnings.iter().any(|warning| matches!(
        warning,
        ExportWarning::DisconnectedComponents { roots } if roots.len() == 2
    )));
    let (export_paths, export_warnings) = order(&st, ExportOrdering::ReadingFlow);
    assert_eq!(export_paths, report.paths);
    assert_eq!(export_warnings, report.warnings);
}

#[test]
fn reading_flow_prefers_the_longer_chain_at_a_merge() {
    let (st, _rx) = canvas_state(
        "c",
        &[
            ("long-start.md", 300.0, 0.0, "a"),
            ("long-middle.md", 200.0, 0.0, "b"),
            ("merge.md", 100.0, 100.0, "c"),
            ("short-start.md", -100.0, 0.0, "d"),
        ],
        &[
            (1, "long-start.md", "long-middle.md"),
            (2, "long-middle.md", "merge.md"),
            (3, "short-start.md", "merge.md"),
        ],
    );
    let report = reading_flow(&st);
    assert_eq!(
        names(&report.paths),
        ["long-start.md", "long-middle.md", "merge.md", "short-start.md"]
    );
    assert_eq!(report.edge_resolutions.iter().find(|edge| edge.connection_id == 3).unwrap().status, EdgeResolutionStatus::Overridden);
}

#[test]
fn reading_flow_orders_components_by_their_topmost_then_leftmost_piece() {
    // Four independent two-piece chains. Components are ordered by the
    // `(y, x, path)` of their first piece; each component stays contiguous.
    let (st, _rx) = canvas_state(
        "c",
        &[
            ("right-start.md", 100.0, 1.0, "a"),
            ("left-start.md", 0.0, 200.0, "b"),
            ("lower-start.md", 500.0, 223.0, "c"),
            ("last-start.md", -500.0, 224.0, "d"),
            ("right-end.md", 0.0, 500.0, "e"),
            ("left-end.md", 0.0, 500.0, "f"),
            ("lower-end.md", 0.0, 500.0, "g"),
            ("last-end.md", 0.0, 500.0, "h"),
        ],
        &[
            (1, "right-start.md", "right-end.md"),
            (2, "left-start.md", "left-end.md"),
            (3, "lower-start.md", "lower-end.md"),
            (4, "last-start.md", "last-end.md"),
        ],
    );
    let report = reading_flow(&st);
    assert_eq!(
        names(&report.paths),
        [
            "right-start.md",
            "right-end.md",
            "left-start.md",
            "left-end.md",
            "lower-start.md",
            "lower-end.md",
            "last-start.md",
            "last-end.md",
        ]
    );
}

#[test]
fn reading_flow_uses_path_as_final_tie_breaker() {
    // Same (y, x) for both chains: the path decides which component comes first.
    let (st, _rx) = canvas_state(
        "c",
        &[
            ("b-start.md", 0.0, 10.0, "b"),
            ("a-start.md", 0.0, 10.0, "a"),
            ("b-end.md", 0.0, 300.0, "c"),
            ("a-end.md", 0.0, 300.0, "d"),
        ],
        &[(1, "b-start.md", "b-end.md"), (2, "a-start.md", "a-end.md")],
    );
    let report = reading_flow(&st);
    assert_eq!(
        names(&report.paths),
        ["a-start.md", "a-end.md", "b-start.md", "b-end.md"]
    );
}

#[test]
fn reading_flow_reports_overridden_edges_on_their_connections() {
    let (st, _rx) = canvas_state(
        "c",
        &[
            ("root.md", 0.0, 0.0, "root"),
            ("left.md", 0.0, 224.0, "left"),
            ("right.md", 200.0, 224.0, "right"),
            ("merge.md", 100.0, 448.0, "merge"),
            ("other-start.md", 500.0, 0.0, "other"),
            ("other-end.md", 500.0, 224.0, "end"),
        ],
        &[
            (1, "root.md", "left.md"),
            (2, "root.md", "right.md"),
            (3, "left.md", "merge.md"),
            (4, "right.md", "merge.md"),
            (5, "other-start.md", "other-end.md"),
        ],
    );
    let report = reading_flow(&st);
    assert!(report.warnings.iter().any(|warning| matches!(
        warning,
        ExportWarning::DisconnectedComponents { roots } if roots.len() == 2
    )));
    assert_eq!(
        names(&report.paths),
        ["root.md", "left.md", "merge.md", "root.md", "right.md", "other-start.md", "other-end.md"]
    );
    assert_eq!(
        report.edge_resolutions.iter().find(|edge| edge.connection_id == 4).unwrap().status,
        EdgeResolutionStatus::Overridden
    );
    assert!(report.edge_resolutions.iter()
        .filter(|edge| edge.connection_id != 4)
        .all(|edge| edge.status == EdgeResolutionStatus::Respected));
}

#[test]
fn reading_flow_uses_vertical_position_to_break_equal_chain_weights() {
    let (st, _rx) = canvas_state(
        "c",
        &[
            ("a-start.md", 0.0, 40.0, "a"),
            ("a-middle.md", 0.0, 10.0, "b"),
            ("x-start.md", 0.0, 5.0, "x"),
            ("x-middle.md", 0.0, 10.0, "z"),
            ("merge.md", 0.0, 80.0, "n"),
        ],
        &[
            (1, "a-start.md", "a-middle.md"),
            (2, "a-middle.md", "merge.md"),
            (3, "x-start.md", "x-middle.md"),
            (4, "x-middle.md", "merge.md"),
        ],
    );
    let report = reading_flow(&st);
    assert_eq!(
        names(&report.paths),
        ["x-start.md", "x-middle.md", "merge.md", "a-start.md", "a-middle.md"]
    );
}

#[test]
fn reading_flow_compares_incoming_and_outgoing_chains_at_the_same_junction() {
    let (st, _rx) = canvas_state(
        "c",
        &[
            ("incoming-start.md", 0.0, 20.0, "a"),
            ("incoming-middle.md", 0.0, 30.0, "b"),
            ("junction.md", 0.0, 50.0, "n"),
            ("outgoing-middle.md", 0.0, 5.0, "c"),
            ("outgoing-end.md", 0.0, 15.0, "d"),
            ("short-incoming.md", 0.0, 70.0, "e"),
        ],
        &[
            (1, "incoming-start.md", "incoming-middle.md"),
            (2, "incoming-middle.md", "junction.md"),
            (3, "junction.md", "outgoing-middle.md"),
            (4, "outgoing-middle.md", "outgoing-end.md"),
            (5, "short-incoming.md", "junction.md"),
        ],
    );
    let report = reading_flow(&st);
    assert_eq!(
        names(&report.paths),
        ["junction.md", "outgoing-middle.md", "outgoing-end.md", "incoming-start.md", "incoming-middle.md", "short-incoming.md"]
    );
    assert_eq!(report.edge_resolutions.iter().find(|edge| edge.connection_id == 2).unwrap().status, EdgeResolutionStatus::Overridden);
    assert_eq!(report.edge_resolutions.iter().find(|edge| edge.connection_id == 5).unwrap().status, EdgeResolutionStatus::Overridden);
}

#[test]
fn a_junction_node_does_not_inflate_an_outgoing_chain_weight() {
    let (st, _rx) = canvas_state(
        "c",
        &[
            ("incoming-start.md", 0.0, 20.0, "a"),
            ("incoming-middle.md", 0.0, 30.0, "b"),
            ("junction.md", 0.0, 50.0, "n"),
            ("outgoing.md", 0.0, 0.0, "c"),
            ("short-incoming.md", 0.0, 70.0, "d"),
        ],
        &[
            (1, "incoming-start.md", "incoming-middle.md"),
            (2, "incoming-middle.md", "junction.md"),
            (3, "junction.md", "outgoing.md"),
            (4, "short-incoming.md", "junction.md"),
        ],
    );

    let report = reading_flow(&st);
    assert_eq!(
        names(&report.paths),
        [
            "incoming-start.md",
            "incoming-middle.md",
            "junction.md",
            "short-incoming.md",
            "outgoing.md",
        ]
    );
    assert_eq!(
        report.edge_resolutions.iter().find(|edge| edge.connection_id == 4).unwrap().status,
        EdgeResolutionStatus::Overridden
    );
    assert_eq!(
        report.edge_resolutions.iter().find(|edge| edge.connection_id == 3).unwrap().status,
        EdgeResolutionStatus::Respected
    );
}

#[test]
fn directory_nodes_are_weighted_by_their_resolved_document_sequence() {
    let (st, _rx) = state();
    let mut parent = CanvasMeta::new(p("c"));
    parent.pieces.insert(p("c/section"), lay(0.0, 0.0));
    parent.pieces.insert(p("c/single.md"), lay(100.0, 0.0));
    parent.pieces.insert(p("c/merge.md"), lay(50.0, 100.0));
    parent.connections.push(conn(1, "c/section", "c/merge.md"));
    parent.connections.push(conn(2, "c/single.md", "c/merge.md"));

    let mut nested = CanvasMeta::new(p("c/section"));
    nested.pieces.insert(p("c/section/part-a.md"), lay(0.0, 0.0));
    nested.pieces.insert(p("c/section/part-b.md"), lay(0.0, 100.0));
    nested.connections.push(conn(1, "c/section/part-a.md", "c/section/part-b.md"));

    st.populate(vec![
        entry("c/section/part-a.md", "part a"),
        entry("c/section/part-b.md", "part b"),
        canvas_entry("c/section", &nested),
        entry("c/single.md", "single"),
        entry("c/merge.md", "merge"),
        canvas_entry("c", &parent),
    ]).expect("populate");
    add_directories(&st, &["c", "c/section"]);

    let report = reading_flow(&st);
    assert_eq!(
        names(&report.paths),
        ["part-a.md", "part-b.md", "merge.md", "single.md"]
    );
    assert_eq!(
        report.edge_resolutions.iter().find(|edge| edge.connection_id == 2).unwrap().status,
        EdgeResolutionStatus::Overridden
    );
}

#[test]
fn empty_directories_are_not_canvas_nodes_or_connection_endpoints() {
    let (st, _rx) = canvas_state(
        "c",
        &[("only.md", 0.0, 0.0, "only"), ("empty", 100.0, 0.0, "")],
        &[(1, "empty", "only.md")],
    );
    add_directories(&st, &["c/empty"]);

    let report = reading_flow(&st);
    assert_eq!(names(&report.paths), ["only.md"]);
    assert!(report.edge_resolutions.is_empty());
}

#[test]
fn reading_flow_reports_broken_cycles() {
    let (st, _rx) = canvas_state(
        "c",
        &[("a.md", 0.0, 0.0, "a"), ("b.md", 10.0, 0.0, "b")],
        &[(1, "a.md", "b.md"), (2, "b.md", "a.md")],
    );
    let report = reading_flow(&st);
    assert_eq!(report.paths.len(), 2);
    assert!(report
        .warnings
        .iter()
        .any(|warning| matches!(warning, ExportWarning::CycleBroken { .. })));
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
        entries.push(canvas_entry(folder, &meta));
    }
    st.populate(entries).expect("populate project");
    add_directories(&st, &["books", "books/a", "books/b"]);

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
    assert_eq!(names(&o1), ["root.md", "left.md", "root.md", "right.md", "island.md"]);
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
    assert!(w.contains(&ExportWarning::CycleBroken { path: p("c/b.md") }));
    assert!(w.iter().any(|warning| matches!(
        warning,
        ExportWarning::DisconnectedComponents { roots } if roots.len() == 2
    )));
    assert_eq!(
        names(&o),
        ["b.md", "a.md", "c.md"],
        "connected components are ordered by their topmost canvas position"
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
    let v = serde_json::to_value(ExportWarning::Branch {
        path: p("a.md"),
        targets: vec![p("b.md"), p("c.md")],
    })
    .expect("v");
    assert_eq!(
        v,
        serde_json::json!({"kind":"branch","path":"a.md","targets":["b.md","c.md"]})
    );
    let v = serde_json::to_value(ExportWarning::Merge {
        path: p("c.md"),
        sources: vec![p("a.md"), p("b.md")],
    })
    .expect("v");
    assert_eq!(
        v,
        serde_json::json!({"kind":"merge","path":"c.md","sources":["a.md","b.md"]})
    );
    let v = serde_json::to_value(ExportWarning::DisconnectedComponents {
        roots: vec![p("a.md"), p("x.md")],
    })
    .expect("v");
    assert_eq!(
        v,
        serde_json::json!({"kind":"disconnected_components","roots":["a.md","x.md"]})
    );
    let edge = EdgeResolution {
        connection_id: 7,
        status: EdgeResolutionStatus::Overridden,
        reason: Some("dominance_conflict".into()),
    };
    assert_eq!(
        serde_json::to_value(edge).expect("edge resolution"),
        serde_json::json!({
            "connection_id": 7,
            "status": "overridden",
            "reason": "dominance_conflict"
        })
    );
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
