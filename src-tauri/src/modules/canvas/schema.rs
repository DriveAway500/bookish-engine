use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::ProjectPath;

/// Schema version written by [`CanvasMeta::to_json`].
pub const CURRENT_SCHEMA_VERSION: u32 = 1;
/// Maximum length (in chars) of a connection label.
pub const MAX_LABEL_CHARS: usize = 500;

/// Position, size and collapsed state of a file or directory node on the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PieceLayout {
    /// X position.
    pub x: f64,
    /// Y position.
    pub y: f64,
    /// Width (> 0).
    pub w: f64,
    /// Height (> 0).
    pub h: f64,
    /// Collapsed flag.
    pub collapsed: bool,
    /// Excluded from every generated document (reading order, preview, export).
    /// The node keeps its content, connections and assets; for a directory node
    /// the whole subtree is excluded. Absent from the JSON while `false`, so
    /// canvases written before this flag existed stay byte-identical.
    #[serde(default, skip_serializing_if = "is_false")]
    pub ignored: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// Labeled directed edge between two canvas nodes. `id` is JS-safe (< 2^53).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Connection {
    /// Unique id within the canvas.
    pub id: u64,
    /// Source node (project-relative).
    pub from: ProjectPath,
    /// Target node (project-relative).
    pub to: ProjectPath,
    /// Free-form label (may be empty).
    pub label: String,
}

/// Pan and zoom of the canvas viewport.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewState {
    /// Horizontal pan.
    pub pan_x: f64,
    /// Vertical pan.
    pub pan_y: f64,
    /// Zoom factor (> 0).
    pub zoom: f64,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
        }
    }
}

/// In-memory (and IPC) canvas metadata; paths are root-relative.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanvasMeta {
    /// Canvas folder (root-relative). The project root is the empty string.
    #[serde(deserialize_with = "folder_or_root")]
    pub folder: ProjectPath,
    /// Schema version.
    pub schema_version: u32,
    /// Piece layouts keyed by file or directory path.
    pub pieces: BTreeMap<ProjectPath, PieceLayout>,
    /// Directed edges between canvas nodes.
    pub connections: Vec<Connection>,
    /// Viewport.
    pub view_state: ViewState,
}

/// The wire form of the project root is `""`, which `ProjectPath` itself rejects.
fn folder_or_root<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ProjectPath, D::Error> {
    let raw = String::deserialize(d)?;
    if raw.is_empty() {
        Ok(ProjectPath::root())
    } else {
        ProjectPath::new(raw).map_err(serde::de::Error::custom)
    }
}

// ---- on-disk format (private) -------------------------------------------------

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CanvasFile {
    schema_version: u32,
    pieces: BTreeMap<String, PieceLayout>,
    connections: Vec<ConnectionFile>,
    view_state: ViewStateFile,
}

#[derive(Serialize, Deserialize)]
struct ConnectionFile {
    id: u64,
    from: String,
    to: String,
    #[serde(default)]
    label: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ViewStateFile {
    pan_x: f64,
    pan_y: f64,
    zoom: f64,
}

fn sort_keys(v: Value) -> Value {
    match v {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            let mut out = serde_json::Map::new();
            for (k, val) in entries {
                out.insert(k, sort_keys(val));
            }
            Value::Object(out)
        }
        Value::Array(a) => Value::Array(a.into_iter().map(sort_keys).collect()),
        other => other,
    }
}

impl CanvasMeta {
    /// Empty canvas for `folder` with zoom 1.
    pub fn new(folder: ProjectPath) -> Self {
        Self {
            folder,
            schema_version: CURRENT_SCHEMA_VERSION,
            pieces: BTreeMap::new(),
            connections: Vec::new(),
            view_state: ViewState::default(),
        }
    }

    pub(super) fn invalid(folder: &ProjectPath, reason: impl Into<String>) -> MosaicError {
        MosaicError::InvalidMetadata {
            folder: folder.as_path().to_path_buf(),
            reason: reason.into(),
        }
    }

    /// Parses a canvas file. `folder` (empty path = project root) anchors the
    /// folder-relative piece paths. Only the current schema version is read.
    pub fn from_json(bytes: &[u8], folder: ProjectPath) -> MosaicResult<Self> {
        let file: CanvasFile = serde_json::from_slice(bytes)
            .map_err(|e| Self::invalid(&folder, format!("invalid canvas file: {e}")))?;
        if file.schema_version != CURRENT_SCHEMA_VERSION {
            return Err(Self::invalid(
                &folder,
                format!(
                    "schema version {} is not supported (expected {CURRENT_SCHEMA_VERSION})",
                    file.schema_version
                ),
            ));
        }

        let rel = |s: &str| -> MosaicResult<ProjectPath> {
            let p = ProjectPath::new(s)
                .map_err(|e| Self::invalid(&folder, format!("bad piece path {s:?}: {e}")))?;
            Ok(folder.join(&p))
        };
        let mut pieces = BTreeMap::new();
        for (k, v) in file.pieces {
            pieces.insert(rel(&k)?, v);
        }
        let mut connections = Vec::with_capacity(file.connections.len());
        for c in file.connections {
            connections.push(Connection {
                id: c.id,
                from: rel(&c.from)?,
                to: rel(&c.to)?,
                label: c.label,
            });
        }
        let meta = CanvasMeta {
            folder,
            schema_version: CURRENT_SCHEMA_VERSION,
            pieces,
            connections,
            view_state: ViewState {
                pan_x: file.view_state.pan_x,
                pan_y: file.view_state.pan_y,
                zoom: file.view_state.zoom,
            },
        };
        meta.validate()?;
        Ok(meta)
    }

    /// Deterministic, human-readable serialization (sorted keys, pretty, LF,
    /// trailing newline). Piece paths are written relative to the folder.
    pub fn to_json(&self) -> MosaicResult<Vec<u8>> {
        let rel = |p: &ProjectPath| -> MosaicResult<String> {
            p.strip_prefix(&self.folder)
                .filter(|r| !r.is_root())
                .map(|r| r.to_string_lossy().into_owned())
                .ok_or_else(|| {
                    Self::invalid(
                        &self.folder,
                        format!("piece {p} is outside the canvas folder"),
                    )
                })
        };
        let mut pieces = BTreeMap::new();
        for (k, v) in &self.pieces {
            pieces.insert(rel(k)?, *v);
        }
        let mut conns: Vec<&Connection> = self.connections.iter().collect();
        conns.sort_by_key(|c| c.id);
        let mut connections = Vec::with_capacity(conns.len());
        for c in conns {
            connections.push(ConnectionFile {
                id: c.id,
                from: rel(&c.from)?,
                to: rel(&c.to)?,
                label: c.label.clone(),
            });
        }
        let file = CanvasFile {
            schema_version: CURRENT_SCHEMA_VERSION,
            pieces,
            connections,
            view_state: ViewStateFile {
                pan_x: self.view_state.pan_x,
                pan_y: self.view_state.pan_y,
                zoom: self.view_state.zoom,
            },
        };
        let value = serde_json::to_value(&file)
            .map_err(|e| Self::invalid(&self.folder, format!("serialization failed: {e}")))?;
        let mut out = serde_json::to_vec_pretty(&sort_keys(value))
            .map_err(|e| Self::invalid(&self.folder, format!("serialization failed: {e}")))?;
        out.push(b'\n');
        Ok(out)
    }

    /// Canvas nodes whose paths do not exist according to `exists`.
    pub fn dangling(&self, exists: &dyn Fn(&ProjectPath) -> bool) -> Vec<ProjectPath> {
        self.pieces.keys().filter(|p| !exists(p)).cloned().collect()
    }

    /// Iterator over piece paths in path order.
    pub fn pieces(&self) -> impl Iterator<Item = &ProjectPath> {
        self.pieces.keys()
    }

    /// Connections in stored order.
    pub fn connections(&self) -> &[Connection] {
        &self.connections
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> ProjectPath {
        ProjectPath::new(s).expect("path")
    }

    #[test]
    fn ignored_flag_defaults_for_old_files_and_is_omitted_while_false() {
        // A layout written before the flag existed.
        let old: PieceLayout =
            serde_json::from_str(r#"{"x":1.0,"y":2.0,"w":3.0,"h":4.0,"collapsed":false}"#)
                .expect("old layout");
        assert!(!old.ignored);
        // False is not written: untouched canvases stay byte-identical.
        let json = serde_json::to_string(&old).expect("json");
        assert!(!json.contains("ignored"), "{json}");
        // True round-trips.
        let ign = PieceLayout {
            ignored: true,
            ..old
        };
        let json = serde_json::to_string(&ign).expect("json");
        assert!(json.contains(r#""ignored":true"#), "{json}");
        assert_eq!(
            serde_json::from_str::<PieceLayout>(&json).expect("back"),
            ign
        );
    }

    #[test]
    fn ignored_flag_survives_the_canvas_file() {
        let mut m = sample();
        let key = p("characters/john.md");
        if let Some(l) = m.pieces.get_mut(&key) {
            l.ignored = true;
        }
        let bytes = m.to_json().expect("json");
        let back = CanvasMeta::from_json(&bytes, p("characters")).expect("parse");
        assert!(back.pieces.get(&key).is_some_and(|l| l.ignored));
        assert!(back
            .pieces
            .iter()
            .filter(|(k, _)| **k != key)
            .all(|(_, l)| !l.ignored));
    }

    fn sample() -> CanvasMeta {
        let mut m = CanvasMeta::new(p("characters"));
        m.pieces.insert(
            p("characters/john.md"),
            PieceLayout {
                x: 0.0,
                y: 0.0,
                w: 320.0,
                h: 240.0,
                collapsed: false,
                ignored: false,
            },
        );
        m.pieces.insert(
            p("characters/anna.md"),
            PieceLayout {
                x: 400.0,
                y: 10.5,
                w: 320.0,
                h: 240.0,
                collapsed: true,
                ignored: false,
            },
        );
        m.connections.push(Connection {
            id: 2,
            from: p("characters/anna.md"),
            to: p("characters/john.md"),
            label: String::new(),
        });
        m.connections.push(Connection {
            id: 1,
            from: p("characters/john.md"),
            to: p("characters/anna.md"),
            label: "sister".into(),
        });
        m
    }

    #[test]
    fn round_trip_and_deterministic_bytes() {
        let m = sample();
        let a = m.to_json().expect("json");
        let b = m.to_json().expect("json");
        assert_eq!(a, b);
        assert!(a.ends_with(b"\n") && !a.contains(&b'\r'));
        let text = String::from_utf8(a.clone()).expect("utf8");
        assert!(text.contains("\"john.md\"") && !text.contains("characters/john.md"));
        let back = CanvasMeta::from_json(&a, p("characters")).expect("parse");
        let mut expected = m.clone();
        expected.connections.sort_by_key(|c| c.id);
        assert_eq!(back, expected);
        assert_eq!(back.to_json().expect("json"), a);
    }

    #[test]
    fn folder_rename_does_not_invalidate_file() {
        let bytes = sample().to_json().expect("json");
        let moved = CanvasMeta::from_json(&bytes, p("book/people")).expect("parse");
        assert!(moved.pieces.contains_key(&p("book/people/john.md")));
        assert_eq!(moved.folder, p("book/people"));
    }

    #[test]
    fn rejects_invalid_values() {
        let mut m = sample();
        m.pieces.get_mut(&p("characters/john.md")).expect("p").x = f64::NAN;
        assert!(m.validate().is_err());
        let mut m = sample();
        m.pieces.get_mut(&p("characters/john.md")).expect("p").w = f64::INFINITY;
        assert!(m.validate().is_err());
        let mut m = sample();
        m.pieces.get_mut(&p("characters/john.md")).expect("p").h = 0.0;
        assert!(m.validate().is_err());
        let mut m = sample();
        m.connections[0].from = p("characters/ghost.md");
        assert!(m.validate().is_err());
        let mut m = sample();
        m.connections[0].id = m.connections[1].id;
        assert!(m.validate().is_err());
        let mut m = sample();
        m.view_state.zoom = 0.0;
        assert!(m.validate().is_err());
        let mut m = sample();
        m.connections[0].label = "x".repeat(501);
        assert!(m.validate().is_err());
        assert!(sample().validate().is_ok(), "empty label is accepted");
    }

    #[test]
    fn unversioned_future_and_malformed_files_are_rejected() {
        let ok = br#"{"schemaVersion":1,"pieces":{},"connections":[],"viewState":{"panX":0,"panY":0,"zoom":1}}"#;
        assert!(CanvasMeta::from_json(ok, p("c")).is_ok());
        for bad in [
            &br#"{"schemaVersion":2,"pieces":{},"connections":[],"viewState":{"panX":0,"panY":0,"zoom":1}}"#[..],
            br#"{"pieces":{},"connections":[],"viewState":{"panX":0,"panY":0,"zoom":1}}"#,
            b"{nope",
            b"[]",
        ] {
            assert!(
                matches!(CanvasMeta::from_json(bad, p("c")), Err(MosaicError::InvalidMetadata { .. })),
                "{}",
                String::from_utf8_lossy(bad)
            );
        }
    }

    #[test]
    fn the_root_canvas_round_trips_with_root_relative_paths() {
        let mut m = CanvasMeta::new(ProjectPath::root());
        let lay = PieceLayout {
            x: 1.0,
            y: 2.0,
            w: 3.0,
            h: 4.0,
            collapsed: true,
            ignored: false,
        };
        m.pieces.insert(p("a.md"), lay);
        m.pieces.insert(p("notes"), lay);
        m.connections.push(Connection {
            id: 7,
            from: p("a.md"),
            to: p("notes"),
            label: String::new(),
        });
        let json = m.to_json().expect("json");
        let text = String::from_utf8(json.clone()).expect("utf8");
        assert!(text.contains("\"a.md\"") && text.contains("\"notes\""));
        assert_eq!(
            CanvasMeta::from_json(&json, ProjectPath::root()).expect("parse"),
            m
        );
    }

    #[test]
    fn the_wire_form_of_the_root_folder_is_the_empty_string() {
        let m = CanvasMeta::new(ProjectPath::root());
        let v = serde_json::to_value(&m).expect("ser");
        assert_eq!(v["folder"], "");
        let back: CanvasMeta = serde_json::from_value(v).expect("de");
        assert!(back.folder.is_root());
        let nested: CanvasMeta =
            serde_json::from_value(serde_json::to_value(CanvasMeta::new(p("a/b"))).expect("ser"))
                .expect("de");
        assert_eq!(nested.folder, p("a/b"));
    }

    #[test]
    fn dangling_and_outside_folder() {
        let m = sample();
        let d = m.dangling(&|p| p.file_name() != "anna.md");
        assert_eq!(d, vec![p("characters/anna.md")]);
        let mut bad = sample();
        bad.pieces.insert(
            p("other/x.md"),
            PieceLayout {
                x: 0.0,
                y: 0.0,
                w: 1.0,
                h: 1.0,
                collapsed: false,
                ignored: false,
            },
        );
        assert!(bad.to_json().is_err());
        assert_eq!(m.pieces().count(), 2);
        assert_eq!(m.connections().len(), 2);
    }

    #[test]
    fn wire_format_is_snake_case_like_the_ts_contract() {
        let v = serde_json::to_value(sample()).expect("v");
        assert!(v.get("schema_version").is_some() && v.get("view_state").is_some());
        assert!(v["view_state"].get("pan_x").is_some());
        assert!(v["pieces"]["characters/john.md"].get("collapsed").is_some());
    }
}
