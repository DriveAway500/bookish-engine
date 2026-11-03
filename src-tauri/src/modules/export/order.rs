use crate::modules::error::MosaicResult;
use crate::modules::paths::ProjectPath;
use crate::modules::store::ProjectState;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

#[derive(Clone, Debug)]
pub enum ExportSource {
    Folder(ProjectPath),
    ExplicitOrder(Vec<ProjectPath>),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", content = "path", rename_all = "snake_case")]
pub enum ExportWarning {
    MissingDocument(ProjectPath),
    EmptyCanvas(ProjectPath),
}

pub fn resolve_order(
    state: &ProjectState,
    source: &ExportSource,
) -> MosaicResult<(Vec<ProjectPath>, Vec<ExportWarning>)> {
    match source {
        ExportSource::ExplicitOrder(paths) => {
            let warnings = paths.iter().filter(|path| !state.contains(path))
                .cloned().map(ExportWarning::MissingDocument).collect();
            Ok((paths.clone(), warnings))
        }
        ExportSource::Folder(folder) => {
            let Some(canvas) = state.get_canvas(folder) else {
                return Ok((Vec::new(), vec![ExportWarning::EmptyCanvas(folder.clone())]));
            };
            let pieces: BTreeSet<_> = canvas.pieces()
                .filter(|path| state.contains(path))
                .cloned().collect();
            if pieces.is_empty() {
                return Ok((Vec::new(), vec![ExportWarning::EmptyCanvas(folder.clone())]));
            }

            let mut adjacency: HashMap<ProjectPath, Vec<ProjectPath>> = HashMap::new();
            for connection in canvas.connections() {
                if pieces.contains(&connection.from) && pieces.contains(&connection.to) {
                    adjacency.entry(connection.from.clone()).or_default().push(connection.to.clone());
                }
            }
            for targets in adjacency.values_mut() {
                targets.sort();
                targets.dedup();
            }

            let mut indegree: HashMap<ProjectPath, usize> = pieces
                .iter()
                .cloned()
                .map(|path| (path, 0))
                .collect();
            let mut undirected: HashMap<ProjectPath, Vec<ProjectPath>> = pieces
                .iter()
                .cloned()
                .map(|path| (path, Vec::new()))
                .collect();
            for (from, targets) in &adjacency {
                for to in targets {
                    *indegree.entry(to.clone()).or_default() += 1;
                    undirected.entry(from.clone()).or_default().push(to.clone());
                    undirected.entry(to.clone()).or_default().push(from.clone());
                }
            }

            let mut roots: Vec<_> = indegree
                .iter()
                .filter(|(_, degree)| **degree == 0)
                .map(|(path, _)| path.clone())
                .collect();
            roots.sort();
            let reachable = reachable_from_roots(&roots, &adjacency);
            let mut ready: VecDeque<_> = roots.into_iter().collect();
            let mut ordered = Vec::with_capacity(pieces.len());
            while let Some(path) = ready.pop_front() {
                ordered.push(path.clone());
                if let Some(targets) = adjacency.get(&path) {
                    for target in targets {
                        if let Some(degree) = indegree.get_mut(target) {
                            *degree = degree.saturating_sub(1);
                            if *degree == 0 {
                                ready.push_back(target.clone());
                            }
                        }
                    }
                }
            }

            let disconnected = component_count(&pieces, &undirected) > 1;
            if disconnected || ordered.len() != pieces.len() || reachable.len() != pieces.len() {
                Ok((pieces.into_iter().collect(), Vec::new()))
            } else {
                Ok((ordered, Vec::new()))
            }
        }
    }
}


fn component_count(
    pieces: &BTreeSet<ProjectPath>,
    neighbors: &HashMap<ProjectPath, Vec<ProjectPath>>,
) -> usize {
    let mut visited = HashSet::new();
    let mut components = 0;
    for path in pieces {
        if !visited.insert(path.clone()) {
            continue;
        }
        components += 1;
        let mut stack = vec![path.clone()];
        while let Some(current) = stack.pop() {
            if let Some(next) = neighbors.get(&current) {
                for neighbor in next {
                    if visited.insert(neighbor.clone()) {
                        stack.push(neighbor.clone());
                    }
                }
            }
        }
    }
    components
}

fn reachable_from_roots(
    roots: &[ProjectPath],
    adjacency: &HashMap<ProjectPath, Vec<ProjectPath>>,
) -> HashSet<ProjectPath> {
    let mut seen = HashSet::new();
    let mut stack = roots.to_vec();
    while let Some(node) = stack.pop() {
        if !seen.insert(node.clone()) { continue; }
        if let Some(children) = adjacency.get(&node) {
            stack.extend(children.iter().cloned());
        }
    }
    seen
}

