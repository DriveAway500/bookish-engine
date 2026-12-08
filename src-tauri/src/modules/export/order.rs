use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::linearize::{linearize, Arrow};

use super::{
    EdgeResolution, EdgeResolutionStatus, ExportOrdering, ExportSource, ExportWarning,
    ReadingOrderReport,
};
use crate::modules::assets::is_image_path;
use crate::modules::canvas::{Connection, PieceLayout};
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::{DirEntry, EntryKind, ProjectPath};
use crate::modules::store::ProjectState;

type Key = (OrdF64, OrdF64, ProjectPath);

/// Total-ordered f64; canvas values are validated as finite before reaching this module.
#[derive(Debug, Clone, Copy, PartialEq)]
struct OrdF64(f64);
impl Eq for OrdF64 {}
impl PartialOrd for OrdF64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for OrdF64 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

fn key(path: &ProjectPath, layout: &PieceLayout) -> Key {
    (OrdF64(layout.y), OrdF64(layout.x), path.clone())
}

#[derive(Clone)]
struct ResolvedNode {
    path: ProjectPath,
    layout: PieceLayout,
    weight: usize,
    expanded: Vec<ProjectPath>,
}

struct ResolvedCanvas {
    documents: Vec<ProjectPath>,
    warnings: Vec<ExportWarning>,
    edge_resolutions: Vec<EdgeResolution>,
}

fn hidden(path: &ProjectPath) -> bool {
    path.to_string_lossy()
        .split('/')
        .any(|part| part.starts_with('.'))
}

fn is_markdown(path: &ProjectPath) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
}

fn default_layout(index: usize) -> PieceLayout {
    PieceLayout {
        x: 48.0 + (index % 3) as f64 * 312.0,
        y: 96.0 + (index / 3) as f64 * 224.0,
        w: 264.0,
        h: 168.0,
        collapsed: false,
        ignored: false,
    }
}

fn direct_children(state: &ProjectState, folder: &ProjectPath) -> Vec<DirEntry> {
    state
        .list_dir(folder)
        .into_iter()
        .filter(|entry| !hidden(&entry.path))
        .collect()
}

/// Resolve a folder recursively. Directories are graph nodes whose weight is the
/// number of Markdown documents in their already-resolved child canvas.
fn resolve_canvas_recursive(
    state: &ProjectState,
    folder: &ProjectPath,
    ordering: ExportOrdering,
    depth: usize,
) -> MosaicResult<ResolvedCanvas> {
    if depth > 128 {
        return Err(MosaicError::Export {
            reason: format!("directory nesting is too deep while resolving {folder}"),
        });
    }

    if !state.is_dir(folder) {
        return Err(MosaicError::not_found(folder.as_path()));
    }
    let metadata = match state.load_canvas(folder) {
        Ok(meta) => Some(meta),
        Err(MosaicError::NotFound { .. }) => None,
        Err(error) => return Err(error),
    };
    let children = direct_children(state, folder);
    let child_by_path: HashMap<ProjectPath, DirEntry> = children
        .iter()
        .cloned()
        .map(|entry| (entry.path.clone(), entry))
        .collect();

    let mut candidates: BTreeSet<ProjectPath> =
        children.iter().map(|entry| entry.path.clone()).collect();
    if let Some(meta) = &metadata {
        candidates.extend(meta.pieces.keys().cloned());
    }

    let layouts = metadata
        .as_ref()
        .map(|meta| meta.pieces.clone())
        .unwrap_or_default();
    let connections = metadata
        .as_ref()
        .map(|meta| meta.connections.clone())
        .unwrap_or_default();

    let mut nodes = Vec::new();
    let mut warnings = Vec::new();
    let mut auto_index = layouts.len();

    for path in candidates {
        if path.parent_folder().as_ref() != Some(folder) || hidden(&path) {
            continue;
        }

        let layout = layouts.get(&path).copied().unwrap_or_else(|| {
            let value = default_layout(auto_index);
            auto_index += 1;
            value
        });

        // Ignored nodes are dropped before the graph exists: they are never a
        // node, never an endpoint of an edge (so nothing bridges over them) and
        // an ignored directory is not even entered, which excludes its subtree.
        if layout.ignored {
            continue;
        }

        match child_by_path.get(&path).map(|entry| entry.kind) {
            Some(EntryKind::File) if is_image_path(&path) => {
                nodes.push(ResolvedNode {
                    path: path.clone(),
                    layout,
                    weight: 1,
                    expanded: vec![path],
                });
            }
            Some(EntryKind::File) if is_markdown(&path) => {
                if state.read_file(&path).is_some() {
                    nodes.push(ResolvedNode {
                        path: path.clone(),
                        layout,
                        weight: 1,
                        expanded: vec![path],
                    });
                } else {
                    warnings.push(ExportWarning::MissingDocument { path });
                }
            }
            Some(EntryKind::File) => {
                if layouts.contains_key(&path) {
                    warnings.push(ExportWarning::SkippedNonMarkdown { path });
                }
            }
            Some(EntryKind::Dir) => {
                let nested = resolve_canvas_recursive(state, &path, ordering, depth + 1)?;
                if nested.documents.is_empty() {
                    warnings.extend(
                        nested.warnings.into_iter().filter(|warning| {
                            !matches!(warning, ExportWarning::EmptyCanvas { .. })
                        }),
                    );
                    continue;
                }
                warnings.extend(nested.warnings);
                nodes.push(ResolvedNode {
                    path,
                    layout,
                    weight: nested.documents.len(),
                    expanded: nested.documents,
                });
            }
            None => {
                if layouts.contains_key(&path) {
                    warnings.push(ExportWarning::MissingDocument { path });
                }
            }
        }
    }

    if nodes.is_empty() {
        warnings.push(ExportWarning::EmptyCanvas {
            path: folder.clone(),
        });
        return Ok(ResolvedCanvas {
            documents: Vec::new(),
            warnings,
            edge_resolutions: Vec::new(),
        });
    }

    let node_paths: HashSet<ProjectPath> = nodes.iter().map(|node| node.path.clone()).collect();
    let valid_connections: Vec<Connection> = connections
        .into_iter()
        .filter(|connection| {
            connection.from != connection.to
                && node_paths.contains(&connection.from)
                && node_paths.contains(&connection.to)
        })
        .collect();

    let (ordered_nodes, edge_resolutions, mut graph_warnings) =
        resolve_graph(&nodes, &valid_connections, ordering)?;
    warnings.append(&mut graph_warnings);

    let by_path: HashMap<ProjectPath, &ResolvedNode> =
        nodes.iter().map(|node| (node.path.clone(), node)).collect();
    let mut documents = Vec::new();
    for path in ordered_nodes {
        if let Some(node) = by_path.get(&path) {
            documents.extend(node.expanded.iter().cloned());
        }
    }

    Ok(ResolvedCanvas {
        documents,
        warnings,
        edge_resolutions,
    })
}

/// Whether `path`, or any folder above it, is marked ignored in its canvas.
pub(super) fn is_ignored(state: &ProjectState, path: &ProjectPath) -> bool {
    let mut current = path.clone();
    while let Some(parent) = current.parent_folder() {
        if let Ok(meta) = state.load_canvas(&parent) {
            if meta
                .pieces
                .get(&current)
                .is_some_and(|layout| layout.ignored)
            {
                return true;
            }
        }
        if parent.is_root() {
            break;
        }
        current = parent;
    }
    false
}

/// Resolves a folder source, recursively expanding directory nodes.
pub fn resolve_order(
    state: &ProjectState,
    source: &ExportSource,
    ordering: ExportOrdering,
) -> MosaicResult<(Vec<ProjectPath>, Vec<ExportWarning>)> {
    match source {
        ExportSource::ExplicitOrder(paths) => {
            let mut warnings = Vec::new();
            let mut output = Vec::new();
            for path in paths {
                if is_ignored(state, path) {
                    continue;
                }
                let present = if is_image_path(path) {
                    state.contains(path)
                } else {
                    state.read_file(path).is_some()
                };
                if present {
                    output.push(path.clone());
                } else {
                    warnings.push(ExportWarning::MissingDocument { path: path.clone() });
                }
            }
            Ok((output, warnings))
        }
        ExportSource::Folder(folder) => {
            let resolved = resolve_canvas_recursive(state, folder, ordering, 0)?;
            Ok((resolved.documents, resolved.warnings))
        }
    }
}

/// Generated Books reading order and edge-level resolution status for the visible canvas.
pub fn resolve_reading_flow(
    state: &ProjectState,
    folder: &ProjectPath,
) -> MosaicResult<ReadingOrderReport> {
    let resolved = resolve_canvas_recursive(state, folder, ExportOrdering::ReadingFlow, 0)?;
    Ok(ReadingOrderReport {
        paths: resolved.documents,
        warnings: resolved.warnings,
        edge_resolutions: resolved.edge_resolutions,
    })
}

/// Orders the nodes of one canvas. `Alphabetical` and `Spatial` are plain sorts; every other ordering
/// linearizes the connection graph (see `linearize.rs`): a family of complete source-to-sink routes that
/// covers every arrow at minimum length, decided by weights and ids only. Positions play no part in it.
/// The result may name a node more than once: the same document is then repeated in the output.
fn resolve_graph(
    nodes: &[ResolvedNode],
    connections: &[Connection],
    ordering: ExportOrdering,
) -> MosaicResult<(Vec<ProjectPath>, Vec<EdgeResolution>, Vec<ExportWarning>)> {
    let mut warnings = Vec::new();

    if matches!(ordering, ExportOrdering::Alphabetical) {
        let mut output: Vec<ProjectPath> = nodes.iter().map(|node| node.path.clone()).collect();
        output.sort();
        return Ok((output, Vec::new(), warnings));
    }
    if matches!(ordering, ExportOrdering::Spatial) {
        let layouts: HashMap<ProjectPath, PieceLayout> = nodes
            .iter()
            .map(|node| (node.path.clone(), node.layout))
            .collect();
        let mut output: Vec<ProjectPath> = nodes.iter().map(|node| node.path.clone()).collect();
        output.sort_by_key(|path| layouts.get(path).map(|layout| key(path, layout)));
        return Ok((output, Vec::new(), warnings));
    }

    let index: HashMap<&ProjectPath, usize> = nodes
        .iter()
        .enumerate()
        .map(|(position, node)| (&node.path, position))
        .collect();
    // Two arrows between the same pair are one adjacency: the smallest id names it, and
    // every connection of the pair shares its fate.
    let mut pairs = BTreeMap::<(usize, usize), Vec<u64>>::new();
    for connection in connections {
        if let (Some(from), Some(to)) = (index.get(&connection.from), index.get(&connection.to)) {
            pairs.entry((*from, *to)).or_default().push(connection.id);
        }
    }
    let arrows: Vec<Arrow> = pairs
        .iter()
        .filter_map(|((from, to), ids)| {
            ids.iter().min().map(|id| Arrow {
                id: *id,
                from: *from,
                to: *to,
            })
        })
        .collect();
    let paths: Vec<ProjectPath> = nodes.iter().map(|node| node.path.clone()).collect();
    let weights: Vec<usize> = nodes.iter().map(|node| node.weight).collect();
    let result = linearize(&paths, &weights, &arrows).map_err(|reason| MosaicError::Export {
        reason: format!("could not linearize the canvas: {reason}"),
    })?;

    for start in &result.cycle_starts {
        if let Some(node) = nodes.get(*start) {
            warnings.push(ExportWarning::CycleBroken {
                path: node.path.clone(),
            });
        }
    }
    if result.block_roots.len() > 1 {
        warnings.push(ExportWarning::DisconnectedComponents {
            roots: result
                .block_roots
                .iter()
                .filter_map(|root| nodes.get(*root).map(|node| node.path.clone()))
                .collect(),
        });
    }

    // Every arrow is respected except the ones removed to break cycles.
    let cut: HashSet<u64> = result
        .removed
        .iter()
        .filter_map(|position| arrows.get(*position).map(|arrow| arrow.id))
        .collect();
    let cut_pairs: HashSet<(usize, usize)> = arrows
        .iter()
        .filter(|arrow| cut.contains(&arrow.id))
        .map(|arrow| (arrow.from, arrow.to))
        .collect();
    let mut edge_resolutions = Vec::with_capacity(connections.len());
    for connection in connections {
        let was_cut = index
            .get(&connection.from)
            .zip(index.get(&connection.to))
            .is_some_and(|(from, to)| cut_pairs.contains(&(*from, *to)));
        edge_resolutions.push(EdgeResolution {
            connection_id: connection.id,
            status: if was_cut {
                EdgeResolutionStatus::Overridden
            } else {
                EdgeResolutionStatus::Respected
            },
            reason: was_cut.then(|| "cycle_resolution".to_string()),
        });
    }
    edge_resolutions.sort_by_key(|resolution| resolution.connection_id);

    let output = result
        .occurrences
        .iter()
        .filter_map(|position| nodes.get(*position).map(|node| node.path.clone()))
        .collect();
    Ok((output, edge_resolutions, warnings))
}
