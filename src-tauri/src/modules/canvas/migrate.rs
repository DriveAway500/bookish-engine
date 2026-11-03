use super::schema::{CanvasMeta, ViewState, CURRENT_SCHEMA_VERSION};
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::ProjectPath;

pub(super) fn from_json(bytes: &[u8], folder: ProjectPath) -> MosaicResult<CanvasMeta> {
    let folder_path = folder.as_path().to_path_buf();
    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(|error| MosaicError::InvalidMetadata {
        folder: folder_path.clone(),
        reason: error.to_string(),
    })?;
    let version_raw = value.get("schema_version").and_then(serde_json::Value::as_u64).unwrap_or(0);
    if version_raw > u64::from(CURRENT_SCHEMA_VERSION) {
        return Err(MosaicError::InvalidMetadata {
            folder: folder_path,
            reason: format!("unsupported schema version {version_raw}"),
        });
    }
    let version = version_raw as u32;

    let mut value = value;
    if let Some(object) = value.as_object_mut() {
        object.insert("folder".into(), serde_json::Value::String(folder.to_string_lossy().into_owned()));
        object.entry("schema_version").or_insert(serde_json::Value::from(0));
    }
    let mut meta: CanvasMeta = serde_json::from_value(value).map_err(|error| MosaicError::InvalidMetadata {
        folder: folder.as_path().to_path_buf(),
        reason: error.to_string(),
    })?;
    // Version 0 predates view_state and collapsed; serde defaults perform this migration.
    if version == 0 && meta.view_state == ViewState::default() {
        meta.view_state.zoom = 1.0;
    }
    meta.folder = folder;
    meta.schema_version = CURRENT_SCHEMA_VERSION;
    Ok(meta)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_v0_and_serializes_as_v1() {
        let folder = ProjectPath::new("characters").unwrap();
        let legacy = br#"{"schema_version":0,"pieces":{},"connections":[]}"#;
        let meta = from_json(legacy, folder.clone()).unwrap();
        assert_eq!(meta.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(meta.folder, folder);
        let encoded = meta.to_json().unwrap();
        let value: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(value["schema_version"], CURRENT_SCHEMA_VERSION);
        assert!(value["view_state"].is_object());
    }

    #[test]
    fn rejects_unknown_newer_schema_versions() {
        let folder = ProjectPath::new("characters").unwrap();
        let future = br#"{"schema_version":999,"pieces":{},"connections":[]}"#;
        assert!(matches!(from_json(future, folder), Err(MosaicError::InvalidMetadata { .. })));
    }
}
