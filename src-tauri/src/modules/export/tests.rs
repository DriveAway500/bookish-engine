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
        ignored: false,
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
    let folder = if folder.is_empty() {
        ProjectPath::root()
    } else {
        p(folder)
    };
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

fn status_of(report: &ReadingOrderReport, id: u64) -> EdgeResolutionStatus {
    report
        .edge_resolutions
        .iter()
        .find(|edge| edge.connection_id == id)
        .map(|edge| edge.status.clone())
        .expect("edge resolution")
}

fn all_respected(report: &ReadingOrderReport) -> bool {
    report
        .edge_resolutions
        .iter()
        .all(|edge| edge.status == EdgeResolutionStatus::Respected)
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
fn reading_flow_includes_isolated_pieces_as_independent_blocks() {
    // The chain (weight 3) is a block; the island (weight 1) is another. Blocks go by the weight of their
    // heaviest route, not by where the pieces lie on the canvas.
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
        [
            "untitled.md",
            "untitled2.md",
            "untitled-3.md",
            "untitled-2.md"
        ],
        "two arrows between the same pair are one adjacency, not a repetition"
    );
    assert!(report.warnings.iter().any(|warning| matches!(
        warning,
        ExportWarning::DisconnectedComponents { roots } if roots.len() == 2
    )));
    assert!(all_respected(&report));
    let (export_paths, export_warnings) = order(&st, ExportOrdering::ReadingFlow);
    assert_eq!(export_paths, report.paths);
    assert_eq!(export_warnings, report.warnings);
}

#[test]
fn reading_flow_covers_both_arrows_of_a_merge_by_repeating_the_merge() {
    // Two routes reach `merge`: the heavier one goes first, and no arrow is sacrificed.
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
        [
            "long-start.md",
            "long-middle.md",
            "merge.md",
            "short-start.md",
            "merge.md"
        ]
    );
    assert!(all_respected(&report));
}

#[test]
fn reading_flow_orders_blocks_by_weight_then_smallest_id_never_by_position() {
    // Four independent two-piece chains of equal weight. Their canvas positions say right, left, lower,
    // last; the smallest id of each block says last, left, lower, right.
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
            "last-start.md",
            "last-end.md",
            "left-start.md",
            "left-end.md",
            "lower-start.md",
            "lower-end.md",
            "right-start.md",
            "right-end.md",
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
fn reading_flow_respects_every_arrow_of_a_diamond_and_orders_blocks_by_weight() {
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
    // The diamond is balanced, so it is two complete routes; the heavier block (3 > 2) comes first.
    assert_eq!(
        names(&report.paths),
        [
            "root.md",
            "left.md",
            "merge.md",
            "root.md",
            "right.md",
            "merge.md",
            "other-start.md",
            "other-end.md"
        ]
    );
    assert!(all_respected(&report), "no arrow is sacrificed");
}

#[test]
fn equal_route_weights_are_broken_by_ids_never_by_vertical_position() {
    // x-* sit higher on the canvas than a-*, which used to put them first.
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
        [
            "a-start.md",
            "a-middle.md",
            "merge.md",
            "x-start.md",
            "x-middle.md",
            "merge.md"
        ]
    );
}

#[test]
fn a_junction_repeats_its_tail_and_the_heavier_arm_meets_the_first_unit() {
    // junction has two arrows in and one out (δ = 1): the outgoing chain is traversed twice, once per
    // arriving arm. The heavier arm (incoming-middle, chain of 2) pairs with the first unit.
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
        [
            "incoming-start.md",
            "incoming-middle.md",
            "junction.md",
            "outgoing-middle.md",
            "outgoing-end.md",
            "short-incoming.md",
            "junction.md",
            "outgoing-middle.md",
            "outgoing-end.md"
        ]
    );
    assert!(all_respected(&report));
}

#[test]
fn a_merge_into_a_single_continuation_repeats_only_what_follows() {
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
            "outgoing.md",
            "short-incoming.md",
            "junction.md",
            "outgoing.md",
        ]
    );
    assert!(all_respected(&report));
}

#[test]
fn directory_nodes_are_weighted_by_their_resolved_document_sequence() {
    let (st, _rx) = state();
    let mut parent = CanvasMeta::new(p("c"));
    parent.pieces.insert(p("c/section"), lay(0.0, 0.0));
    parent.pieces.insert(p("c/single.md"), lay(100.0, 0.0));
    parent.pieces.insert(p("c/merge.md"), lay(50.0, 100.0));
    parent.connections.push(conn(1, "c/section", "c/merge.md"));
    parent
        .connections
        .push(conn(2, "c/single.md", "c/merge.md"));

    let mut nested = CanvasMeta::new(p("c/section"));
    nested
        .pieces
        .insert(p("c/section/part-a.md"), lay(0.0, 0.0));
    nested
        .pieces
        .insert(p("c/section/part-b.md"), lay(0.0, 100.0));
    nested
        .connections
        .push(conn(1, "c/section/part-a.md", "c/section/part-b.md"));

    st.populate(vec![
        entry("c/section/part-a.md", "part a"),
        entry("c/section/part-b.md", "part b"),
        canvas_entry("c/section", &nested),
        entry("c/single.md", "single"),
        entry("c/merge.md", "merge"),
        canvas_entry("c", &parent),
    ])
    .expect("populate");
    add_directories(&st, &["c", "c/section"]);

    // The directory weighs 2 (its resolved sequence), so its route (2 + 1) outweighs single → merge (1 + 1)
    // and goes first. Both arrows into `merge` are covered by repeating it.
    let report = reading_flow(&st);
    assert_eq!(
        names(&report.paths),
        [
            "part-a.md",
            "part-b.md",
            "merge.md",
            "single.md",
            "merge.md"
        ]
    );
    assert!(all_respected(&report));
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
    assert_eq!(
        names(&o1),
        ["root.md", "left.md", "root.md", "right.md", "island.md"]
    );
}

#[test]
fn cycles_are_broken_by_a_dfs_from_the_smallest_id_and_reported() {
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
    // The DFS starts at a.md (smallest id): a → b is a tree edge, b → a closes the cycle and is removed.
    assert!(w.contains(&ExportWarning::CycleBroken { path: p("c/a.md") }));
    assert!(w.iter().any(|warning| matches!(
        warning,
        ExportWarning::DisconnectedComponents { roots } if roots.len() == 2
    )));
    assert_eq!(
        names(&o),
        ["a.md", "b.md", "c.md"],
        "positions play no part"
    );
    let report = reading_flow(&st);
    assert_eq!(status_of(&report, 1), EdgeResolutionStatus::Respected);
    assert_eq!(status_of(&report, 2), EdgeResolutionStatus::Overridden);
    assert_eq!(
        report
            .edge_resolutions
            .iter()
            .find(|e| e.connection_id == 2)
            .and_then(|e| e.reason.as_deref()),
        Some("cycle_resolution")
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
        reason: Some("cycle_resolution".into()),
    };
    assert_eq!(
        serde_json::to_value(edge).expect("edge resolution"),
        serde_json::json!({
            "connection_id": 7,
            "status": "overridden",
            "reason": "cycle_resolution"
        })
    );
    let r = ExportReport {
        documents: 1,
        assets: 3,
        total_bytes: 2,
        warnings: vec![],
    };
    assert_eq!(
        serde_json::to_value(r).expect("v"),
        serde_json::json!({"documents":1,"assets":3,"total_bytes":2,"warnings":[]})
    );
}

// ---- images, ignore and asset export -------------------------------------------

fn png_bytes(color: [u8; 4]) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba(color));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .expect("png");
    out.into_inner()
}

fn gif_bytes() -> Vec<u8> {
    use image::codecs::gif::GifEncoder;
    use image::{Delay, Frame, Rgba, RgbaImage};
    let mut buf = Vec::new();
    {
        let mut enc = GifEncoder::new(&mut buf);
        for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
            let f = RgbaImage::from_pixel(3, 3, Rgba(color));
            enc.encode_frame(Frame::from_parts(
                f,
                0,
                0,
                Delay::from_numer_denom_ms(50, 1),
            ))
            .expect("frame");
        }
    }
    buf
}

/// One canvas piece: `(file name, x, y, ignored, text content or "" for images)`.
type Item<'a> = (&'a str, f64, f64, bool, &'a str);

struct Fixture {
    dir: tempfile::TempDir,
    st: Arc<ProjectState>,
    _rx: mpsc::Receiver<crate::modules::persist::PersistCommand>,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tmp");
        let (tx, rx) = mpsc::channel(64);
        let (etx, _) = broadcast::channel(16);
        let st = ProjectState::new(dir.path().into(), tx, etx);
        Self { dir, st, _rx: rx }
    }

    fn write(&self, rel: &str, bytes: &[u8]) {
        let abs = self.dir.path().join(rel);
        std::fs::create_dir_all(abs.parent().expect("parent")).expect("mkdir");
        std::fs::write(abs, bytes).expect("write");
    }

    fn out(&self, name: &str) -> PathBuf {
        let d = self.dir.path().join("export");
        std::fs::create_dir_all(&d).expect("export dir");
        d.join(name)
    }

    /// Registers `folder` with a canvas holding `items` and `conns`. Names that
    /// are not `.md` are image files that must already exist on disk.
    fn canvas(&self, folder: &str, items: &[Item<'_>], conns: &[(u64, &str, &str)]) {
        let mut meta = CanvasMeta::new(if folder.is_empty() {
            ProjectPath::root()
        } else {
            p(folder)
        });
        let prefix = if folder.is_empty() {
            String::new()
        } else {
            format!("{folder}/")
        };
        let mut entries = Vec::new();
        let mut extra = Vec::new();
        for (name, x, y, ignored, content) in items {
            let path = format!("{prefix}{name}");
            let mut l = lay(*x, *y);
            l.ignored = *ignored;
            meta.pieces.insert(p(&path), l);
            if name.ends_with(".md") {
                entries.push(entry(&path, content));
            } else if crate::modules::assets::is_image_path(&p(&path)) {
                extra.push(DirEntry {
                    path: p(&path),
                    kind: EntryKind::File,
                    size: 1,
                    modified: std::time::SystemTime::UNIX_EPOCH,
                });
            }
        }
        for (id, a, b) in conns {
            meta.connections
                .push(conn(*id, &format!("{prefix}{a}"), &format!("{prefix}{b}")));
        }
        entries.push(canvas_entry(folder, &meta));
        self.st.populate(entries).expect("populate");
        if !folder.is_empty() {
            extra.push(dir(folder));
        }
        let mut tree = self.st.tree();
        tree.retain(|e| !extra.iter().any(|x| x.path == e.path));
        tree.extend(extra);
        self.st.set_tree(tree);
    }

    fn flow(&self, folder: &str) -> Vec<String> {
        let f = if folder.is_empty() {
            ProjectPath::root()
        } else {
            p(folder)
        };
        let r = resolve_reading_flow(&self.st, &f).expect("flow");
        r.paths.iter().map(|x| x.to_string()).collect()
    }

    fn export_md(&self, folder: &str, name: &str) -> (ExportReport, String) {
        let f = if folder.is_empty() {
            ProjectPath::root()
        } else {
            p(folder)
        };
        let mut o = options(
            ExportSource::Folder(f),
            ExportFormat::Markdown,
            self.out(name),
        );
        o.ordering = ExportOrdering::ReadingFlow;
        o.include_toc = false;
        o.number_chapters = false;
        let report = export(&self.st, &o).expect("export");
        let text = std::fs::read_to_string(self.out(name)).expect("read output");
        (report, text)
    }
}

#[test]
fn an_ignored_item_never_bridges_its_neighbours() {
    // z → b → c with b ignored. If the removed node bridged its neighbours the document would be
    // `z c`; without invented arrows z and c are unrelated blocks, ordered by id: `c z`.
    let fx = Fixture::new();
    fx.canvas(
        "c",
        &[
            ("z.md", 0.0, 100.0, false, "Z"),
            ("b.md", 0.0, 50.0, true, "B"),
            ("c.md", 0.0, 0.0, false, "C"),
        ],
        &[(1, "z.md", "b.md"), (2, "b.md", "c.md")],
    );
    assert_eq!(fx.flow("c"), ["c/c.md", "c/z.md"]);
    let (_, text) = fx.export_md("c", "o.md");
    assert!(!text.contains('B') && text.find('C') < text.find('Z'));
    let report = resolve_reading_flow(&fx.st, &p("c")).expect("flow");
    assert!(
        report.edge_resolutions.is_empty(),
        "edges of ignored nodes are gone"
    );
    // z and c really are unrelated now; that is all the graph may say.
    assert!(
        matches!(
            report.warnings.as_slice(),
            [ExportWarning::DisconnectedComponents { .. }]
        ),
        "{:?}",
        report.warnings
    );
}

#[test]
fn restoring_an_ignored_item_brings_back_its_connections() {
    let fx = Fixture::new();
    let items = |ignored| {
        vec![
            ("z.md", 0.0, 100.0, false, "Z"),
            ("b.md", 0.0, 50.0, ignored, "B"),
            ("c.md", 0.0, 0.0, false, "C"),
        ]
    };
    let conns = [(1, "z.md", "b.md"), (2, "b.md", "c.md")];
    fx.canvas("c", &items(true), &conns);
    assert_eq!(fx.flow("c"), ["c/c.md", "c/z.md"]);
    fx.canvas("c", &items(false), &conns);
    assert_eq!(fx.flow("c"), ["c/z.md", "c/b.md", "c/c.md"]);
}

#[test]
fn an_ignored_directory_excludes_its_whole_subtree() {
    let fx = Fixture::new();
    fx.canvas("d/inner", &[("deep.md", 0.0, 0.0, false, "DEEP")], &[]);
    fx.canvas(
        "d",
        &[
            ("x.md", 0.0, 0.0, false, "X"),
            ("inner", 400.0, 0.0, false, ""),
        ],
        &[],
    );
    fx.canvas(
        "",
        &[
            ("keep.md", 0.0, 0.0, false, "KEEP"),
            ("d", 400.0, 0.0, true, ""),
        ],
        &[],
    );
    assert_eq!(fx.flow(""), ["keep.md"]);
    let (_, text) = fx.export_md("", "o.md");
    assert!(text.contains("KEEP") && !text.contains("X") && !text.contains("DEEP"));
    // Restoring the directory brings every descendant back.
    fx.canvas(
        "",
        &[
            ("keep.md", 0.0, 0.0, false, "KEEP"),
            ("d", 400.0, 0.0, false, ""),
        ],
        &[],
    );
    // No arrows: every item is a block of its own. `d` (2 documents) outweighs `keep.md` (1) and goes
    // first; inside it, `inner` sorts before `x.md` by id.
    assert_eq!(fx.flow(""), ["d/inner/deep.md", "d/x.md", "keep.md"]);
}

#[test]
fn ignoring_a_nested_directory_leaves_its_siblings_alone() {
    let fx = Fixture::new();
    fx.canvas("d/inner", &[("deep.md", 0.0, 0.0, false, "DEEP")], &[]);
    fx.canvas(
        "d",
        &[
            ("x.md", 0.0, 0.0, false, "X"),
            ("inner", 400.0, 0.0, true, ""),
        ],
        &[],
    );
    fx.canvas("", &[("d", 0.0, 0.0, false, "")], &[]);
    assert_eq!(fx.flow(""), ["d/x.md"]);
}

#[test]
fn explicit_order_also_honours_ignore_including_ancestors() {
    let fx = Fixture::new();
    fx.canvas(
        "d",
        &[
            ("x.md", 0.0, 0.0, false, "X"),
            ("y.md", 0.0, 0.0, true, "Y"),
        ],
        &[],
    );
    fx.canvas("", &[("d", 0.0, 0.0, false, "")], &[]);
    let src = ExportSource::ExplicitOrder(vec![p("d/x.md"), p("d/y.md")]);
    let (got, _) = resolve_order(&fx.st, &src, ExportOrdering::Connections).expect("order");
    assert_eq!(names(&got), ["x.md"]);
    fx.canvas("", &[("d", 0.0, 0.0, true, "")], &[]);
    let (got, _) = resolve_order(&fx.st, &src, ExportOrdering::Connections).expect("order");
    assert!(got.is_empty());
}

#[test]
fn an_image_item_follows_the_same_sequencing_as_a_document() {
    let fx = Fixture::new();
    fx.write("c/example-image.png", &png_bytes([1, 2, 3, 255]));
    fx.canvas(
        "c",
        &[
            ("intro.md", 0.0, 300.0, false, "Some introductory text.\n"),
            ("example-image.png", 0.0, 200.0, false, ""),
            (
                "after.md",
                0.0,
                0.0,
                false,
                "Additional content after the image.\n",
            ),
        ],
        // The arrows disagree with the positions: they decide.
        &[
            (1, "intro.md", "example-image.png"),
            (2, "example-image.png", "after.md"),
        ],
    );
    assert_eq!(
        fx.flow("c"),
        ["c/intro.md", "c/example-image.png", "c/after.md"]
    );
    let (report, text) = fx.export_md("c", "doc.md");
    assert_eq!(
        text,
        "Some introductory text.\n\n![Example image](example-image.png)\n\nAdditional content after the image.\n"
    );
    assert_eq!((report.documents, report.assets), (2, 1));
    assert_eq!(
        std::fs::read(fx.out("example-image.png")).expect("copied"),
        png_bytes([1, 2, 3, 255])
    );
}

#[test]
fn ignored_images_are_neither_placed_nor_exported() {
    let fx = Fixture::new();
    fx.write("c/gone.png", &png_bytes([9, 9, 9, 255]));
    fx.canvas(
        "c",
        &[
            ("a.md", 0.0, 0.0, false, "A\n"),
            ("gone.png", 0.0, 10.0, true, ""),
        ],
        &[],
    );
    let (report, text) = fx.export_md("c", "o.md");
    assert_eq!(text, "A\n");
    assert_eq!(report.assets, 0);
    assert!(!fx.out("gone.png").exists());
}

#[test]
fn colliding_image_names_get_deterministic_distinct_files() {
    let fx = Fixture::new();
    fx.write("a/pic.png", &png_bytes([1, 0, 0, 255]));
    fx.write("b/pic.png", &png_bytes([0, 1, 0, 255]));
    fx.canvas("a", &[("pic.png", 0.0, 0.0, false, "")], &[]);
    fx.canvas("b", &[("pic.png", 0.0, 0.0, false, "")], &[]);
    fx.canvas(
        "",
        &[("a", 0.0, 0.0, false, ""), ("b", 0.0, 100.0, false, "")],
        &[(1, "a", "b")],
    );
    let (report, text) = fx.export_md("", "o.md");
    assert_eq!(text, "![Pic](pic.png)\n\n![Pic](pic-2.png)\n");
    assert_eq!(report.assets, 2);
    assert_eq!(
        std::fs::read(fx.out("pic.png")).expect("1"),
        png_bytes([1, 0, 0, 255])
    );
    assert_eq!(
        std::fs::read(fx.out("pic-2.png")).expect("2"),
        png_bytes([0, 1, 0, 255])
    );
}

#[test]
fn a_gif_item_is_exported_as_a_static_png() {
    let fx = Fixture::new();
    fx.write("c/anim.gif", &gif_bytes());
    fx.canvas("c", &[("anim.gif", 0.0, 0.0, false, "")], &[]);
    let (_, text) = fx.export_md("c", "o.md");
    assert_eq!(text, "![Anim](anim.png)\n");
    let out = std::fs::read(fx.out("anim.png")).expect("png");
    assert!(out.starts_with(b"\x89PNG"));
    let px = image::load_from_memory(&out).expect("decode").to_rgba8();
    assert_eq!(px.get_pixel(0, 0).0, [255, 0, 0, 255], "first frame");
    assert!(!fx.out("anim.gif").exists());
}

#[test]
fn local_references_inside_documents_are_exported_and_rewritten() {
    let fx = Fixture::new();
    fx.write("c/img/shot one.png", &png_bytes([5, 5, 5, 255]));
    fx.write("shared/top.png", &png_bytes([6, 6, 6, 255]));
    let doc = "# T\n\n![a](img/shot%20one.png \"t\") ![ext](https://x.test/a.png) ![b](../shared/top.png) ![c](missing.png)\n";
    fx.canvas("c", &[("a.md", 0.0, 0.0, false, doc)], &[]);
    let (report, text) = fx.export_md("c", "o.md");
    assert!(text.contains("![a](shot-one.png \"t\")"), "{text}");
    assert!(
        text.contains("![ext](https://x.test/a.png)"),
        "external untouched"
    );
    assert!(text.contains("![b](top.png)"), "{text}");
    assert!(
        text.contains("![c](missing.png)"),
        "unresolved stays as written"
    );
    assert!(report.warnings.iter().any(|w| matches!(w,
        ExportWarning::UnresolvedImage { reference, .. } if reference == "missing.png")));
    assert_eq!(report.assets, 2);
    assert!(fx.out("shot-one.png").exists() && fx.out("top.png").exists());
    assert!(
        !text.contains("img/") && !text.contains("../"),
        "no internal paths leak"
    );
}

#[test]
fn an_ignored_image_that_a_document_references_is_still_exported() {
    let fx = Fixture::new();
    fx.write("c/pic.png", &png_bytes([7, 7, 7, 255]));
    fx.write("c/unused.png", &png_bytes([8, 8, 8, 255]));
    fx.canvas(
        "c",
        &[
            ("a.md", 0.0, 0.0, false, "![p](pic.png)\n"),
            ("pic.png", 0.0, 10.0, true, ""),
            ("unused.png", 0.0, 20.0, true, ""),
        ],
        &[],
    );
    let (report, text) = fx.export_md("c", "o.md");
    assert_eq!(
        text, "![p](pic.png)\n",
        "the image appears once, from the text"
    );
    assert_eq!(report.assets, 1);
    assert!(fx.out("pic.png").exists() && !fx.out("unused.png").exists());
}

#[test]
fn exported_images_are_idempotent_and_overwrites_are_reported() {
    let fx = Fixture::new();
    fx.write("c/pic.png", &png_bytes([1, 1, 1, 255]));
    fx.canvas("c", &[("pic.png", 0.0, 0.0, false, "")], &[]);
    let (first, _) = fx.export_md("c", "o.md");
    assert!(first.warnings.is_empty());
    let (second, _) = fx.export_md("c", "o.md");
    assert!(second.warnings.is_empty(), "identical file: no warning");
    std::fs::write(fx.out("pic.png"), b"someone else's").expect("w");
    let (third, _) = fx.export_md("c", "o.md");
    assert!(third.warnings.iter().any(
        |w| matches!(w, ExportWarning::AssetOverwritten { file_name } if file_name == "pic.png")
    ));
}

#[test]
fn the_export_is_self_contained_when_moved() {
    let fx = Fixture::new();
    fx.write("c/pic.png", &png_bytes([4, 4, 4, 255]));
    fx.canvas(
        "c",
        &[
            ("a.md", 0.0, 0.0, false, "x\n"),
            ("pic.png", 0.0, 10.0, false, ""),
        ],
        &[(1, "a.md", "pic.png")],
    );
    let (_, text) = fx.export_md("c", "o.md");
    let moved = fx.dir.path().join("elsewhere");
    std::fs::create_dir_all(&moved).expect("mk");
    std::fs::copy(fx.out("o.md"), moved.join("o.md")).expect("md");
    std::fs::copy(fx.out("pic.png"), moved.join("pic.png")).expect("png");
    for line in text.lines().filter(|l| l.starts_with("![")) {
        let href = line
            .split('(')
            .nth(1)
            .and_then(|r| r.strip_suffix(')'))
            .expect("href");
        assert!(!href.contains('/') && moved.join(href).is_file(), "{href}");
    }
}

#[test]
fn toc_skips_images_and_chapters_number_across_them() {
    let fx = Fixture::new();
    fx.write("c/pic.png", &png_bytes([4, 4, 4, 255]));
    fx.canvas(
        "c",
        &[
            ("a.md", 0.0, 0.0, false, "# One\n"),
            ("pic.png", 0.0, 10.0, false, ""),
            ("b.md", 0.0, 20.0, false, "# Two\n"),
        ],
        &[(1, "a.md", "pic.png"), (2, "pic.png", "b.md")],
    );
    let mut o = options(
        ExportSource::Folder(p("c")),
        ExportFormat::Markdown,
        fx.out("o.md"),
    );
    o.ordering = ExportOrdering::ReadingFlow;
    o.include_toc = true;
    o.number_chapters = true;
    export(&fx.st, &o).expect("export");
    let text = std::fs::read_to_string(fx.out("o.md")).expect("read");
    assert!(
        text.contains("- [Chapter 1: One](#chapter-1-one)")
            && text.contains("- [Chapter 2: Two](#chapter-2-two)")
    );
    assert!(
        !text.contains("- pic") && !text.contains("- [Pic"),
        "{text}"
    );
    assert!(
        text.contains("# Chapter 1: One\n\n![Pic](pic.png)\n\n# Chapter 2: Two"),
        "{text}"
    );
}

#[test]
fn docx_embeds_canvas_images_and_reports_the_ones_it_cannot() {
    let fx = Fixture::new();
    fx.write("c/pic.png", &png_bytes([4, 4, 4, 255]));
    fx.write("c/w.webp", b"RIFF\0\0\0\0WEBPVP8 junk");
    fx.canvas(
        "c",
        &[
            ("a.md", 0.0, 0.0, false, "hello\n"),
            ("pic.png", 0.0, 10.0, false, ""),
            ("w.webp", 0.0, 20.0, false, ""),
        ],
        &[(1, "a.md", "pic.png"), (2, "pic.png", "w.webp")],
    );
    let mut o = options(
        ExportSource::Folder(p("c")),
        ExportFormat::Docx,
        fx.out("o.docx"),
    );
    o.ordering = ExportOrdering::ReadingFlow;
    let report = export(&fx.st, &o).expect("docx");
    assert!(report.warnings.iter().any(
        |w| matches!(w, ExportWarning::ImageNotEmbedded { path } if path.file_name() == "w.webp")
    ));
    let zip = std::fs::read(fx.out("o.docx")).expect("docx bytes");
    assert!(
        zip.windows(10).any(|w| w == b"word/media"),
        "an image part is in the package"
    );
}
