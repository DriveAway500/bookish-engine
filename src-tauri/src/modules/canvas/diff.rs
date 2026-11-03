use super::schema::{CanvasMeta, Connection};
use crate::modules::paths::ProjectPath;
use std::collections::{BTreeSet, HashSet};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CanvasDiff {
    pub added_pieces: Vec<ProjectPath>,
    pub removed_pieces: Vec<ProjectPath>,
    pub moved: Vec<PieceMove>,
    pub connections_added: Vec<Connection>,
    pub connections_removed: Vec<Connection>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PieceMove {
    pub path: ProjectPath,
    pub from: (f64, f64),
    pub to: (f64, f64),
}

pub fn diff_canvases(a: &CanvasMeta, b: &CanvasMeta) -> CanvasDiff {
    let a_paths: BTreeSet<_> = a.pieces.keys().cloned().collect();
    let b_paths: BTreeSet<_> = b.pieces.keys().cloned().collect();
    let added_pieces = b_paths.difference(&a_paths).cloned().collect();
    let removed_pieces = a_paths.difference(&b_paths).cloned().collect();

    let mut moved = Vec::new();
    for path in a_paths.intersection(&b_paths) {
        if let (Some(old), Some(new)) = (a.pieces.get(path), b.pieces.get(path)) {
            if old.x != new.x || old.y != new.y {
                moved.push(PieceMove { path: path.clone(), from: (old.x, old.y), to: (new.x, new.y) });
            }
        }
    }

    let a_connections: HashSet<_> = a.connections.iter().map(connection_key).collect();
    let b_connections: HashSet<_> = b.connections.iter().map(connection_key).collect();
    let connections_added = b.connections.iter().filter(|item| !a_connections.contains(&connection_key(item))).cloned().collect();
    let connections_removed = a.connections.iter().filter(|item| !b_connections.contains(&connection_key(item))).cloned().collect();

    CanvasDiff { added_pieces, removed_pieces, moved, connections_added, connections_removed }
}

fn connection_key(connection: &Connection) -> (ProjectPath, ProjectPath, String) {
    (connection.from.clone(), connection.to.clone(), connection.label.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::canvas::{PieceLayout, ViewState};
    use std::collections::BTreeMap;

    fn layout(x: f64) -> PieceLayout { PieceLayout { x, y: 0.0, w: 100.0, h: 100.0, collapsed: false } }

    #[test]
    fn computes_piece_and_connection_changes() {
        let folder = ProjectPath::new("chapters").unwrap();
        let a = ProjectPath::new("chapters/a.md").unwrap();
        let b = ProjectPath::new("chapters/b.md").unwrap();
        let c = ProjectPath::new("chapters/c.md").unwrap();
        let mut old_pieces = BTreeMap::new();
        old_pieces.insert(a.clone(), layout(0.0));
        old_pieces.insert(b.clone(), layout(1.0));
        let mut new_pieces = BTreeMap::new();
        new_pieces.insert(a.clone(), layout(9.0));
        new_pieces.insert(c.clone(), layout(2.0));
        let old = CanvasMeta { folder: folder.clone(), schema_version: 1, pieces: old_pieces, connections: vec![], view_state: ViewState::default() };
        let new = CanvasMeta { folder, schema_version: 1, pieces: new_pieces, connections: vec![], view_state: ViewState::default() };
        let diff = diff_canvases(&old, &new);
        assert_eq!(diff.added_pieces, vec![c]);
        assert_eq!(diff.removed_pieces, vec![b]);
        assert_eq!(diff.moved.len(), 1);
        assert_eq!(diff.moved[0].path, a);
    }
}
