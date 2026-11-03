use super::schema::CanvasMeta;
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::ProjectPath;

pub(super) fn validate(meta: &CanvasMeta, exists: &dyn Fn(&ProjectPath) -> bool) -> MosaicResult<()> {
    let invalid = |reason: String| MosaicError::InvalidMetadata {
        folder: meta.folder.as_path().to_path_buf(),
        reason,
    };

    for (path, layout) in &meta.pieces {
        if !layout.x.is_finite() || !layout.y.is_finite() || !layout.w.is_finite() || !layout.h.is_finite() {
            return Err(invalid(format!("piece coordinates are not finite: {}", path.to_string_lossy())));
        }
        if !exists(path) {
            return Err(invalid(format!("referenced piece does not exist: {}", path.to_string_lossy())));
        }
    }

    for connection in &meta.connections {
        if !meta.pieces.contains_key(&connection.from) || !meta.pieces.contains_key(&connection.to) {
            return Err(invalid(format!("connection {} references a missing piece", connection.id)));
        }
        if connection.label.trim().is_empty() {
            return Err(invalid(format!("connection {} has an empty label", connection.id)));
        }
    }
    Ok(())
}
