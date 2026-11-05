use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet};

use super::{ExportOrdering, ExportSource, ExportWarning};
use crate::modules::canvas::PieceLayout;
use crate::modules::error::MosaicResult;
use crate::modules::paths::ProjectPath;
use crate::modules::store::ProjectState;

type Key = (OrdF64, OrdF64, ProjectPath);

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
            };
            Ok((ordered, warnings))
        }
    }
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
