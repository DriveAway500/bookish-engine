use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeSet, HashMap, HashSet};

use super::{ExportOrdering, ExportSource, ExportWarning, ReadingOrderReport};
use crate::modules::canvas::PieceLayout;
use crate::modules::error::MosaicResult;
use crate::modules::paths::ProjectPath;
use crate::modules::store::ProjectState;

type Key = (OrdF64, OrdF64, ProjectPath);
type FlowKey = (Reverse<usize>, OrdF64, OrdF64, ProjectPath);
const READING_Y_BAND_HEIGHT: f64 = 224.0;

/// Total-ordered f64 (canvas numbers are validated finite).
#[derive(Debug, Clone, Copy, PartialEq)]
struct OrdF64(f64);
impl Eq for OrdF64 {}
impl PartialOrd for OrdF64 {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for OrdF64 {
    fn cmp(&self, o: &Self) -> Ordering {
        self.0.total_cmp(&o.0)
    }
}

fn key(path: &ProjectPath, l: &PieceLayout) -> Key {
    (OrdF64(l.y), OrdF64(l.x), path.clone())
}

/// Decides which documents are exported and in what order.
pub fn resolve_order(
    state: &ProjectState,
    source: &ExportSource,
    ordering: ExportOrdering,
) -> MosaicResult<(Vec<ProjectPath>, Vec<ExportWarning>)> {
    let mut warnings = Vec::new();
    match source {
        ExportSource::ExplicitOrder(paths) => {
            let mut out = Vec::new();
            for p in paths {
                if state.read_file(p).is_some() {
                    out.push(p.clone());
                } else {
                    warnings.push(ExportWarning::MissingDocument { path: p.clone() });
                }
            }
            Ok((out, warnings))
        }
        ExportSource::Folder(folder) => {
            let meta = state.load_canvas(folder)?;
            let mut nodes: Vec<(ProjectPath, PieceLayout)> = Vec::new();
            for (path, layout) in &meta.pieces {
                if path.extension() != Some("md") {
                    warnings.push(ExportWarning::SkippedNonMarkdown { path: path.clone() });
                } else if state.read_file(path).is_none() {
                    warnings.push(ExportWarning::MissingDocument { path: path.clone() });
                } else {
                    nodes.push((path.clone(), *layout));
                }
            }
            if nodes.is_empty() {
                warnings.push(ExportWarning::EmptyCanvas {
                    path: folder.clone(),
                });
                return Ok((Vec::new(), warnings));
            }
            let ordered = match ordering {
                ExportOrdering::Alphabetical => {
                    let mut v: Vec<ProjectPath> = nodes.into_iter().map(|(p, _)| p).collect();
                    v.sort();
                    v
                }
                ExportOrdering::Spatial => {
                    let mut v: Vec<Key> = nodes.iter().map(|(p, l)| key(p, l)).collect();
                    v.sort();
                    v.into_iter().map(|k| k.2).collect()
                }
                ExportOrdering::Connections => {
                    let edges: Vec<(ProjectPath, ProjectPath)> = meta
                        .connections
                        .iter()
                        .map(|c| (c.from.clone(), c.to.clone()))
                        .collect();
                    topo(&nodes, &edges, &mut warnings)
                }
                ExportOrdering::ReadingFlow => {
                    let mut report = resolve_reading_flow_nodes(nodes, &meta.connections);
                    warnings.append(&mut report.warnings);
                    return Ok((report.paths, warnings));
                }
            };
            Ok((ordered, warnings))
        }
    }
}

/// Builds the Books order from connected Markdown pieces only.
pub fn resolve_reading_flow(
    state: &ProjectState,
    folder: &ProjectPath,
) -> MosaicResult<ReadingOrderReport> {
    let meta = state.load_canvas(folder)?;
    let mut nodes = Vec::new();
    let mut warnings = Vec::new();
    for (path, layout) in &meta.pieces {
        if path.extension() != Some("md") {
            warnings.push(ExportWarning::SkippedNonMarkdown { path: path.clone() });
        } else if state.read_file(path).is_none() {
            warnings.push(ExportWarning::MissingDocument { path: path.clone() });
        } else {
            nodes.push((path.clone(), *layout));
        }
    }
    let mut report = resolve_reading_flow_nodes(nodes, &meta.connections);
    warnings.append(&mut report.warnings);
    report.warnings = warnings;
    Ok(report)
}

fn resolve_reading_flow_nodes(
    nodes: Vec<(ProjectPath, PieceLayout)>,
    connections: &[crate::modules::canvas::Connection],
) -> ReadingOrderReport {
    let node_paths: HashSet<ProjectPath> = nodes.iter().map(|(path, _)| path.clone()).collect();
    let mut edges = HashSet::new();
    for connection in connections {
        if connection.from != connection.to
            && node_paths.contains(&connection.from)
            && node_paths.contains(&connection.to)
        {
            edges.insert((connection.from.clone(), connection.to.clone()));
        }
    }

    let mut outgoing: HashMap<ProjectPath, Vec<ProjectPath>> = HashMap::new();
    let mut incoming: HashMap<ProjectPath, Vec<ProjectPath>> = HashMap::new();
    let mut neighbors: HashMap<ProjectPath, Vec<ProjectPath>> = HashMap::new();
    let mut indegree: HashMap<ProjectPath, usize> =
        nodes.iter().map(|(path, _)| (path.clone(), 0)).collect();
    for (from, to) in &edges {
        outgoing.entry(from.clone()).or_default().push(to.clone());
        incoming.entry(to.clone()).or_default().push(from.clone());
        neighbors.entry(from.clone()).or_default().push(to.clone());
        neighbors.entry(to.clone()).or_default().push(from.clone());
        *indegree.entry(to.clone()).or_default() += 1;
    }
    for paths in outgoing
        .values_mut()
        .chain(incoming.values_mut())
        .chain(neighbors.values_mut())
    {
        paths.sort();
    }

    let connected_nodes: Vec<(ProjectPath, PieceLayout)> = nodes
        .into_iter()
        .filter(|(path, _)| outgoing.contains_key(path) || incoming.contains_key(path))
        .collect();
    if connected_nodes.is_empty() {
        return ReadingOrderReport {
            paths: Vec::new(),
            warnings: Vec::new(),
        };
    }
    let connected_paths: HashSet<ProjectPath> = connected_nodes
        .iter()
        .map(|(path, _)| path.clone())
        .collect();
    let filtered_edges: Vec<(ProjectPath, ProjectPath)> = edges
        .into_iter()
        .filter(|(from, to)| connected_paths.contains(from) && connected_paths.contains(to))
        .collect();

    let mut warnings = Vec::new();
    for (path, _) in &connected_nodes {
        if let Some(targets) = outgoing.get(path).filter(|targets| targets.len() > 1) {
            warnings.push(ExportWarning::Branch {
                path: path.clone(),
                targets: targets.clone(),
            });
        }
        if let Some(sources) = incoming.get(path).filter(|sources| sources.len() > 1) {
            warnings.push(ExportWarning::Merge {
                path: path.clone(),
                sources: sources.clone(),
            });
        }
    }

    let component_roots = component_representatives(&connected_nodes, &neighbors);
    if component_roots.len() > 1 {
        warnings.push(ExportWarning::DisconnectedComponents {
            roots: component_roots,
        });
    }

    // Use the legacy deterministic extension to identify backward cycle edges;
    // depth scores are then computed over only forward edges in this extension.
    let mut ignored_warnings = Vec::new();
    let baseline = topo(&connected_nodes, &filtered_edges, &mut ignored_warnings);
    let positions: HashMap<ProjectPath, usize> = baseline
        .iter()
        .enumerate()
        .map(|(index, path)| (path.clone(), index))
        .collect();
    let layouts: HashMap<ProjectPath, PieceLayout> = connected_nodes
        .iter()
        .map(|(path, layout)| (path.clone(), *layout))
        .collect();
    let mut depth: HashMap<ProjectPath, usize> = connected_nodes
        .iter()
        .map(|(path, _)| (path.clone(), 0))
        .collect();
    for path in baseline.iter().rev() {
        let current_position = positions[path];
        let score = outgoing
            .get(path)
            .into_iter()
            .flatten()
            .filter(|target| {
                positions
                    .get(*target)
                    .is_some_and(|position| *position > current_position)
            })
            .filter_map(|target| depth.get(target).map(|target_depth| target_depth + 1))
            .max()
            .unwrap_or(0);
        depth.insert(path.clone(), score);
    }

    let flow_key = |path: &ProjectPath| {
        let layout = layouts[path];
        (
            Reverse(depth[path]),
            OrdF64((layout.y / READING_Y_BAND_HEIGHT).floor()),
            OrdF64(layout.x),
            path.clone(),
        )
    };
    let mut ready: BTreeSet<FlowKey> = BTreeSet::new();
    let mut remaining = connected_paths;
    for (path, _) in &connected_nodes {
        if indegree.get(path) == Some(&0) {
            ready.insert(flow_key(path));
        }
    }

    let mut paths = Vec::with_capacity(connected_nodes.len());
    while !remaining.is_empty() {
        let next = match ready.pop_first() {
            Some((_, _, _, path)) => path,
            None => {
                let Some(path) = remaining.iter().map(&flow_key).min().map(|key| key.3) else {
                    break;
                };
                warnings.push(ExportWarning::CycleBroken { path: path.clone() });
                path
            }
        };
        if !remaining.remove(&next) {
            continue;
        }
        if let Some(targets) = outgoing.get(&next) {
            for target in targets {
                if let Some(degree) = indegree.get_mut(target) {
                    *degree = degree.saturating_sub(1);
                    if *degree == 0 && remaining.contains(target) {
                        ready.insert(flow_key(target));
                    }
                }
            }
        }
        paths.push(next);
    }

    ReadingOrderReport { paths, warnings }
}

fn component_representatives(
    nodes: &[(ProjectPath, PieceLayout)],
    neighbors: &HashMap<ProjectPath, Vec<ProjectPath>>,
) -> Vec<ProjectPath> {
    let layouts: HashMap<ProjectPath, PieceLayout> = nodes
        .iter()
        .map(|(path, layout)| (path.clone(), *layout))
        .collect();
    let mut visited = HashSet::new();
    let mut representatives = Vec::new();
    for (start, _) in nodes {
        if !visited.insert(start.clone()) {
            continue;
        }
        let mut stack = vec![start.clone()];
        let mut component = vec![start.clone()];
        while let Some(path) = stack.pop() {
            for neighbor in neighbors.get(&path).into_iter().flatten() {
                if visited.insert(neighbor.clone()) {
                    component.push(neighbor.clone());
                    stack.push(neighbor.clone());
                }
            }
        }
        component.sort_by_key(|path| key(path, &layouts[path]));
        if let Some(root) = component.first() {
            representatives.push(root.clone());
        }
    }
    representatives.sort_by_key(|path| key(path, &layouts[path]));
    representatives
}

/// Kahn's algorithm; ties and components by `(y, x, path)`; cycles are cut at
/// the smallest remaining piece and reported.
fn topo(
    nodes: &[(ProjectPath, PieceLayout)],
    edges: &[(ProjectPath, ProjectPath)],
    warnings: &mut Vec<ExportWarning>,
) -> Vec<ProjectPath> {
    let keys: HashMap<&ProjectPath, Key> = nodes.iter().map(|(p, l)| (p, key(p, l))).collect();
    let mut indeg: HashMap<&ProjectPath, usize> = nodes.iter().map(|(p, _)| (p, 0)).collect();
    let mut out_edges: HashMap<&ProjectPath, Vec<&ProjectPath>> = HashMap::new();
    let mut seen: HashSet<(&ProjectPath, &ProjectPath)> = HashSet::new();
    for (a, b) in edges {
        if a == b || !keys.contains_key(a) || !keys.contains_key(b) || !seen.insert((a, b)) {
            continue;
        }
        if let Some(d) = indeg.get_mut(b) {
            *d += 1;
        }
        out_edges.entry(a).or_default().push(b);
    }
    let mut ready: BTreeSet<Key> = BTreeSet::new();
    let mut remaining: BTreeSet<Key> = BTreeSet::new();
    for (p, _) in nodes {
        if let Some(k) = keys.get(p) {
            remaining.insert(k.clone());
            if indeg.get(p) == Some(&0) {
                ready.insert(k.clone());
            }
        }
    }
    let mut result = Vec::with_capacity(nodes.len());
    while !remaining.is_empty() {
        let next = match ready.pop_first() {
            Some(k) => k,
            None => match remaining.first().cloned() {
                Some(k) => {
                    warnings.push(ExportWarning::CycleBroken { path: k.2.clone() });
                    k
                }
                None => break,
            },
        };
        remaining.remove(&next);
        ready.remove(&next);
        let path = next.2;
        if let Some(outs) = out_edges.get(&path) {
            for to in outs {
                if let (Some(d), Some(k)) = (indeg.get_mut(to), keys.get(to)) {
                    if *d > 0 {
                        *d -= 1;
                    }
                    if *d == 0 && remaining.contains(k) {
                        ready.insert(k.clone());
                    }
                }
            }
        }
        result.push(path);
    }
    result
}
