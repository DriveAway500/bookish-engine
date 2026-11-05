use std::collections::HashSet;

use super::schema::{CanvasMeta, MAX_LABEL_CHARS};
use crate::modules::error::MosaicResult;

const MAX_SAFE_ID: u64 = 1 << 53;

impl CanvasMeta {
    /// Structural validation (no I/O). Empty labels are allowed.
    pub fn validate(&self) -> MosaicResult<()> {
        let bad = |reason: String| Err(Self::invalid(&self.folder, reason));
        for (path, l) in &self.pieces {
            if ![l.x, l.y, l.w, l.h].iter().all(|n| n.is_finite()) {
                return bad(format!("piece {path} has a non-finite number"));
            }
            if l.w <= 0.0 || l.h <= 0.0 {
                return bad(format!("piece {path} must have positive width and height"));
            }
        }
        let v = &self.view_state;
        if ![v.pan_x, v.pan_y, v.zoom].iter().all(|n| n.is_finite()) {
            return bad("view state has a non-finite number".into());
        }
        if v.zoom <= 0.0 {
            return bad("zoom must be greater than zero".into());
        }
        let mut seen = HashSet::new();
        for c in &self.connections {
            if c.id >= MAX_SAFE_ID {
                return bad(format!("connection id {} is too large", c.id));
            }
            if !seen.insert(c.id) {
                return bad(format!("duplicate connection id {}", c.id));
            }
            if !self.pieces.contains_key(&c.from) || !self.pieces.contains_key(&c.to) {
                return bad(format!(
                    "connection {} references a piece not on the canvas",
                    c.id
                ));
            }
            if c.label.chars().count() > MAX_LABEL_CHARS {
                return bad(format!(
                    "connection {} label exceeds {MAX_LABEL_CHARS} chars",
                    c.id
                ));
            }
        }
        Ok(())
    }
}
