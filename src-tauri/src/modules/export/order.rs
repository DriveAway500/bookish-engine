use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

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
        resolve_graph(&nodes, &valid_connections, ordering);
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

fn resolve_graph(
    nodes: &[ResolvedNode],
    connections: &[Connection],
    ordering: ExportOrdering,
) -> (Vec<ProjectPath>, Vec<EdgeResolution>, Vec<ExportWarning>) {
    let layouts: HashMap<ProjectPath, PieceLayout> = nodes
        .iter()
        .map(|node| (node.path.clone(), node.layout))
        .collect();
    let mut warnings = Vec::new();

    if matches!(ordering, ExportOrdering::Alphabetical) {
        let mut output: Vec<ProjectPath> = nodes.iter().map(|node| node.path.clone()).collect();
        output.sort();
        return (output, Vec::new(), warnings);
    }
    if matches!(ordering, ExportOrdering::Spatial) {
        let mut output: Vec<ProjectPath> = nodes.iter().map(|node| node.path.clone()).collect();
        output.sort_by_key(|path| key(path, &layouts[path]));
        return (output, Vec::new(), warnings);
    }

    let mut unique_edges = BTreeMap::<(ProjectPath, ProjectPath), Vec<u64>>::new();
    for connection in connections {
        unique_edges
            .entry((connection.from.clone(), connection.to.clone()))
            .or_default()
            .push(connection.id);
    }
    let edges: Vec<(ProjectPath, ProjectPath)> = unique_edges.keys().cloned().collect();

    let baseline = topological_extension(nodes, &edges, &mut warnings);
    let positions: HashMap<ProjectPath, usize> = baseline
        .iter()
        .enumerate()
        .map(|(index, path)| (path.clone(), index))
        .collect();
    let dag_edges: Vec<(ProjectPath, ProjectPath)> = edges
        .iter()
        .filter(|(from, to)| positions[from] < positions[to])
        .cloned()
        .collect();

    let components = connected_components(nodes, &dag_edges, &layouts);
    if components.len() > 1 {
        warnings.push(ExportWarning::DisconnectedComponents {
            roots: components
                .iter()
                .filter_map(|component| component.first().cloned())
                .collect(),
        });
    }

    let mut output = Vec::with_capacity(nodes.len());
    for component in components {
        let component_set: HashSet<ProjectPath> = component.iter().cloned().collect();
        let component_edges: Vec<(ProjectPath, ProjectPath)> = dag_edges
            .iter()
            .filter(|(from, to)| component_set.contains(from) && component_set.contains(to))
            .cloned()
            .collect();
        output.extend(resolve_component(&component, &component_edges, nodes));
    }

    let mut first_positions: HashMap<ProjectPath, Vec<usize>> = HashMap::new();
    for (index, path) in output.iter().enumerate() {
        first_positions.entry(path.clone()).or_default().push(index);
    }

    let mut edge_resolutions = Vec::with_capacity(connections.len());
    for connection in connections {
        let from = first_positions.get(&connection.from);
        let to = first_positions.get(&connection.to);
        let respected = matches!((from, to), (Some(from), Some(to)) if from.iter().any(|a| to.iter().any(|b| a < b)));
        let was_cut_for_cycle = positions
            .get(&connection.from)
            .zip(positions.get(&connection.to))
            .is_some_and(|(source, target)| source >= target);
        edge_resolutions.push(EdgeResolution {
            connection_id: connection.id,
            status: if respected {
                EdgeResolutionStatus::Respected
            } else {
                EdgeResolutionStatus::Overridden
            },
            reason: if respected {
                None
            } else if was_cut_for_cycle {
                Some("cycle_resolution".to_string())
            } else {
                Some("dominance_conflict".to_string())
            },
        });
    }
    edge_resolutions.sort_by_key(|resolution| resolution.connection_id);
    (output, edge_resolutions, warnings)
}

fn connected_components(
    nodes: &[ResolvedNode],
    edges: &[(ProjectPath, ProjectPath)],
    layouts: &HashMap<ProjectPath, PieceLayout>,
) -> Vec<Vec<ProjectPath>> {
    let mut neighbors = HashMap::<ProjectPath, Vec<ProjectPath>>::new();
    for node in nodes {
        neighbors.entry(node.path.clone()).or_default();
    }
    for (from, to) in edges {
        neighbors.entry(from.clone()).or_default().push(to.clone());
        neighbors.entry(to.clone()).or_default().push(from.clone());
    }
    for values in neighbors.values_mut() {
        values.sort();
        values.dedup();
    }

    let mut remaining: HashSet<ProjectPath> = nodes.iter().map(|node| node.path.clone()).collect();
    let mut components = Vec::new();
    while let Some(seed) = remaining
        .iter()
        .min_by_key(|path| key(path, &layouts[*path]))
        .cloned()
    {
        remaining.remove(&seed);
        let mut stack = vec![seed];
        let mut component = Vec::new();
        while let Some(path) = stack.pop() {
            component.push(path.clone());
            if let Some(adjacent) = neighbors.get(&path) {
                for neighbor in adjacent {
                    if remaining.remove(neighbor) {
                        stack.push(neighbor.clone());
                    }
                }
            }
        }
        component.sort_by_key(|path| key(path, &layouts[path]));
        components.push(component);
    }
    components.sort_by_key(|component| component.first().map(|path| key(path, &layouts[path])));
    components
}

fn resolve_component(
    component: &[ProjectPath],
    edges: &[(ProjectPath, ProjectPath)],
    nodes: &[ResolvedNode],
) -> Vec<ProjectPath> {
    let weights: HashMap<ProjectPath, usize> = nodes
        .iter()
        .map(|node| (node.path.clone(), node.weight))
        .collect();
    let layouts: HashMap<ProjectPath, PieceLayout> = nodes
        .iter()
        .map(|node| (node.path.clone(), node.layout))
        .collect();
    let component_set: HashSet<ProjectPath> = component.iter().cloned().collect();
    let mut outgoing = HashMap::<ProjectPath, Vec<ProjectPath>>::new();
    let mut incoming = HashMap::<ProjectPath, Vec<ProjectPath>>::new();
    for (from, to) in edges {
        outgoing.entry(from.clone()).or_default().push(to.clone());
        incoming.entry(to.clone()).or_default().push(from.clone());
    }
    for values in outgoing.values_mut().chain(incoming.values_mut()) {
        values.sort_by_key(|path| key(path, &layouts[path]));
    }

    let is_conflict = |path: &ProjectPath| {
        incoming.get(path).map_or(0, Vec::len) > 1 || outgoing.get(path).map_or(0, Vec::len) > 1
    };
    let mut starts: Vec<ProjectPath> = component
        .iter()
        .filter(|path| incoming.get(*path).map_or(0, Vec::len) == 0 || is_conflict(path))
        .cloned()
        .collect();
    starts.sort_by_key(|path| key(path, &layouts[path]));

    // Sources and junctions begin candidate paths. Starting a path at a junction
    // lets outgoing chains compete with incoming chains at that same node.
    let mut chains = Vec::<Vec<ProjectPath>>::new();
    for start in starts {
        let mut path = vec![start.clone()];
        enumerate_chains(&start, &mut path, &outgoing, &mut chains);
    }
    if chains.is_empty() {
        chains.extend(component.iter().map(|path| vec![path.clone()]));
    }

    chains.sort_by(|left, right| {
        let left_score = first_chain_weight(left, &incoming, &outgoing, &weights);
        let right_score = first_chain_weight(right, &incoming, &outgoing, &weights);
        right_score
            .cmp(&left_score)
            .then_with(|| {
                first_chain_y(left, &incoming, &outgoing, &layouts)
                    .cmp(&first_chain_y(right, &incoming, &outgoing, &layouts))
            })
            .then_with(|| left.cmp(right))
    });

    let mut base_chains = Vec::<Vec<ProjectPath>>::new();
    let mut insertions = BTreeMap::<(usize, usize), Vec<Vec<ProjectPath>>>::new();

    for chain in chains {
        let mut best_match: Option<(usize, usize, usize)> = None;
        for (base_index, base) in base_chains.iter().enumerate() {
            let common = common_suffix_len(base, &chain);
            if common == 0 {
                continue;
            }
            let base_offset = base.len() - common;
            if best_match.map_or(true, |(_, _, best_common)| common > best_common) {
                best_match = Some((base_index, base_offset, common));
            }
        }

        if let Some((base_index, base_offset, common)) = best_match {
            let prefix_len = chain.len() - common;
            if prefix_len == 0 {
                continue;
            }
            let insertion_position = if base_offset == 0 {
                base_chains[base_index].len()
            } else {
                base_offset + 1
            };
            insertions
                .entry((base_index, insertion_position))
                .or_default()
                .push(chain[..prefix_len].to_vec());
        } else {
            base_chains.push(chain);
        }
    }

    let mut result = Vec::new();
    for (base_index, base) in base_chains.iter().enumerate() {
        for index in 0..base.len() {
            result.push(base[index].clone());
            if let Some(groups) = insertions.get(&(base_index, index + 1)) {
                for group in groups {
                    result.extend(group.iter().cloned());
                }
            }
        }
    }

    result.retain(|path| component_set.contains(path));
    result
}

fn enumerate_chains(
    current: &ProjectPath,
    path: &mut Vec<ProjectPath>,
    outgoing: &HashMap<ProjectPath, Vec<ProjectPath>>,
    output: &mut Vec<Vec<ProjectPath>>,
) {
    let next = outgoing.get(current).map(Vec::as_slice).unwrap_or(&[]);
    if next.is_empty() {
        output.push(path.clone());
        return;
    }
    for neighbor in next {
        if path.contains(neighbor) {
            continue;
        }
        path.push(neighbor.clone());
        enumerate_chains(neighbor, path, outgoing, output);
        path.pop();
    }
}

fn first_chain_weight(
    chain: &[ProjectPath],
    incoming: &HashMap<ProjectPath, Vec<ProjectPath>>,
    outgoing: &HashMap<ProjectPath, Vec<ProjectPath>>,
    weights: &HashMap<ProjectPath, usize>,
) -> usize {
    let Some(start) = chain.first() else {
        return 0;
    };
    // The junction is the shared pivot, not part of any branch being measured.
    let start_is_junction =
        incoming.get(start).map_or(0, Vec::len) > 1 || outgoing.get(start).map_or(0, Vec::len) > 1;
    let mut total = 0usize;
    for (index, path) in chain.iter().enumerate() {
        if index == 0 && start_is_junction {
            continue;
        }
        if index > 0
            && (incoming.get(path).map_or(0, Vec::len) > 1
                || outgoing.get(path).map_or(0, Vec::len) > 1)
        {
            break;
        }
        total = total.saturating_add(weights.get(path).copied().unwrap_or(1));
    }
    total
}

fn first_chain_y(
    chain: &[ProjectPath],
    incoming: &HashMap<ProjectPath, Vec<ProjectPath>>,
    outgoing: &HashMap<ProjectPath, Vec<ProjectPath>>,
    layouts: &HashMap<ProjectPath, PieceLayout>,
) -> OrdF64 {
    let Some(start) = chain.first() else {
        return OrdF64(0.0);
    };
    let start_is_junction =
        incoming.get(start).map_or(0, Vec::len) > 1 || outgoing.get(start).map_or(0, Vec::len) > 1;
    let path = if start_is_junction {
        chain.get(1).unwrap_or(start)
    } else {
        start
    };
    OrdF64(layouts.get(path).map_or(0.0, |layout| layout.y))
}

fn common_suffix_len(left: &[ProjectPath], right: &[ProjectPath]) -> usize {
    left.iter()
        .rev()
        .zip(right.iter().rev())
        .take_while(|(a, b)| a == b)
        .count()
}

/// Deterministic topological extension. When a cycle remains, the smallest
/// remaining piece is emitted and backward edges are removed from the working DAG.
fn topological_extension(
    nodes: &[ResolvedNode],
    edges: &[(ProjectPath, ProjectPath)],
    warnings: &mut Vec<ExportWarning>,
) -> Vec<ProjectPath> {
    let layouts: HashMap<ProjectPath, Key> = nodes
        .iter()
        .map(|node| (node.path.clone(), key(&node.path, &node.layout)))
        .collect();
    let mut indegree: HashMap<ProjectPath, usize> =
        nodes.iter().map(|node| (node.path.clone(), 0)).collect();
    let mut outgoing = HashMap::<ProjectPath, Vec<ProjectPath>>::new();
    for (from, to) in edges {
        if from == to || !indegree.contains_key(from) || !indegree.contains_key(to) {
            continue;
        }
        *indegree.entry(to.clone()).or_default() += 1;
        outgoing.entry(from.clone()).or_default().push(to.clone());
    }
    for values in outgoing.values_mut() {
        values.sort_by_key(|path| layouts.get(path).cloned());
    }

    let mut ready = BTreeSet::<Key>::new();
    let mut remaining: BTreeSet<Key> = nodes
        .iter()
        .map(|node| key(&node.path, &node.layout))
        .collect();
    for node in nodes {
        if indegree.get(&node.path) == Some(&0) {
            ready.insert(key(&node.path, &node.layout));
        }
    }

    let mut result = Vec::with_capacity(nodes.len());
    while !remaining.is_empty() {
        let next = match ready.pop_first() {
            Some(key) => key,
            None => {
                let Some(key) = remaining.first().cloned() else {
                    break;
                };
                warnings.push(ExportWarning::CycleBroken {
                    path: key.2.clone(),
                });
                key
            }
        };
        remaining.remove(&next);
        let path = next.2;
        if let Some(targets) = outgoing.get(&path) {
            for target in targets {
                if let Some(degree) = indegree.get_mut(target) {
                    *degree = degree.saturating_sub(1);
                    if *degree == 0 {
                        if let Some(key) = layouts.get(target) {
                            ready.insert(key.clone());
                        }
                    }
                }
            }
        }
        result.push(path);
    }
    result
}
