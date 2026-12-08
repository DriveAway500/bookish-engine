use std::collections::HashSet;

use serde::Serialize;

use super::schema::{CanvasMeta, Connection};
use crate::modules::paths::ProjectPath;

/// A piece whose `(x, y)` changed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PieceMove {
    /// Piece path.
    pub path: ProjectPath,
    /// Old position.
    pub from: (f64, f64),
    /// New position.
    pub to: (f64, f64),
}

/// Semantic difference between two canvases (view state is ignored).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CanvasDiff {
    /// Pieces only in `b`.
    pub added_pieces: Vec<ProjectPath>,
    /// Pieces only in `a`.
    pub removed_pieces: Vec<ProjectPath>,
    /// Pieces whose position changed.
    pub moved: Vec<PieceMove>,
    /// Connections only in `b` (by `(from, to, label)`).
    pub connections_added: Vec<Connection>,
    /// Connections only in `a`.
    pub connections_removed: Vec<Connection>,
}

type ConnKey<'a> = (&'a ProjectPath, &'a ProjectPath, &'a str);

fn key(c: &Connection) -> ConnKey<'_> {
    (&c.from, &c.to, c.label.as_str())
}

/// Computes the semantic diff from `a` (old) to `b` (new).
pub fn diff_canvases(a: &CanvasMeta, b: &CanvasMeta) -> CanvasDiff {
    let added_pieces = b
        .pieces
        .keys()
        .filter(|p| !a.pieces.contains_key(*p))
        .cloned()
        .collect();
    let removed_pieces = a
        .pieces
        .keys()
        .filter(|p| !b.pieces.contains_key(*p))
        .cloned()
        .collect();
    let moved = a
        .pieces
        .iter()
        .filter_map(|(p, la)| {
            let lb = b.pieces.get(p)?;
            (la.x != lb.x || la.y != lb.y).then(|| PieceMove {
                path: p.clone(),
                from: (la.x, la.y),
                to: (lb.x, lb.y),
            })
        })
        .collect();
    let ka: HashSet<ConnKey<'_>> = a.connections.iter().map(key).collect();
    let kb: HashSet<ConnKey<'_>> = b.connections.iter().map(key).collect();
    let connections_added = b
        .connections
        .iter()
        .filter(|c| !ka.contains(&key(c)))
        .cloned()
        .collect();
    let connections_removed = a
        .connections
        .iter()
        .filter(|c| !kb.contains(&key(c)))
        .cloned()
        .collect();
    CanvasDiff {
        added_pieces,
        removed_pieces,
        moved,
        connections_added,
        connections_removed,
    }
}

#[cfg(test)]
mod tests {
    use super::super::schema::PieceLayout;
    use super::*;

    fn p(s: &str) -> ProjectPath {
        ProjectPath::new(s).expect("path")
    }
    fn lay(x: f64, y: f64) -> PieceLayout {
        PieceLayout {
            x,
            y,
            w: 100.0,
            h: 50.0,
            collapsed: false,
            ignored: false,
        }
    }

    #[test]
    fn hand_built_pair() {
        let mut a = CanvasMeta::new(p("c"));
        a.pieces.insert(p("c/a.md"), lay(0.0, 0.0));
        a.pieces.insert(p("c/b.md"), lay(10.0, 10.0));
        a.connections.push(Connection {
            id: 1,
            from: p("c/a.md"),
            to: p("c/b.md"),
            label: "x".into(),
        });
        let mut b = a.clone();
        b.pieces.remove(&p("c/b.md"));
        b.pieces.insert(p("c/n.md"), lay(1.0, 1.0));
        b.pieces.insert(p("c/a.md"), lay(5.0, 0.0));
        b.connections.clear();
        b.view_state.zoom = 3.0;
        let d = diff_canvases(&a, &b);
        assert_eq!(d.added_pieces, vec![p("c/n.md")]);
        assert_eq!(d.removed_pieces, vec![p("c/b.md")]);
        assert_eq!(d.moved.len(), 1);
        assert_eq!(d.moved[0].to, (5.0, 0.0));
        assert_eq!(d.connections_removed.len(), 1);
        assert!(d.connections_added.is_empty());
        assert_eq!(diff_canvases(&a, &a), diff_canvases(&a, &a));
        assert!(diff_canvases(&a, &a).moved.is_empty());
    }

    #[test]
    fn connection_id_change_is_not_a_diff() {
        let mut a = CanvasMeta::new(p("c"));
        a.pieces.insert(p("c/a.md"), lay(0.0, 0.0));
        a.connections.push(Connection {
            id: 1,
            from: p("c/a.md"),
            to: p("c/a.md"),
            label: "".into(),
        });
        let mut b = a.clone();
        b.connections[0].id = 9;
        let d = diff_canvases(&a, &b);
        assert!(d.connections_added.is_empty() && d.connections_removed.is_empty());
    }
}
