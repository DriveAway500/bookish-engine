use serde_json::{json, Value};

use super::schema::{CanvasMeta, CURRENT_SCHEMA_VERSION};
use crate::modules::error::MosaicResult;
use crate::modules::paths::ProjectPath;

/// Runs the migration chain until the document is at the current version.
/// One `vN_to_vN+1` function per step so new versions only add a match arm.
pub(super) fn migrate(mut value: Value, folder: &ProjectPath) -> MosaicResult<Value> {
    if !value.is_object() {
        return Err(CanvasMeta::invalid(
            folder,
            "metadata root must be a JSON object",
        ));
    }
    let mut version = match value.get("schemaVersion") {
        None | Some(Value::Null) => 0,
        Some(v) => v
            .as_u64()
            .ok_or_else(|| CanvasMeta::invalid(folder, "schemaVersion must be an integer"))?,
    };
    if version > u64::from(CURRENT_SCHEMA_VERSION) {
        return Err(CanvasMeta::invalid(
            folder,
            format!("schema version {version} is newer than supported ({CURRENT_SCHEMA_VERSION})"),
        ));
    }
    while version < u64::from(CURRENT_SCHEMA_VERSION) {
        value = match version {
            0 => v0_to_v1(value),
            other => {
                return Err(CanvasMeta::invalid(
                    folder,
                    format!("no migration from version {other}"),
                ))
            }
        };
        version += 1;
    }
    Ok(value)
}

/// v0: no `schemaVersion`, no `viewState`, connections without `id`.
fn v0_to_v1(mut value: Value) -> Value {
    if let Some(obj) = value.as_object_mut() {
        obj.entry("pieces").or_insert_with(|| json!({}));
        if !obj.get("connections").is_some_and(Value::is_array) {
            obj.insert("connections".into(), json!([]));
        }
        if let Some(Value::Array(conns)) = obj.get_mut("connections") {
            for (i, c) in conns.iter_mut().enumerate() {
                if let Some(co) = c.as_object_mut() {
                    co.entry("id").or_insert_with(|| json!(i as u64 + 1));
                    co.entry("label").or_insert_with(|| json!(""));
                }
            }
        }
        obj.entry("viewState")
            .or_insert_with(|| json!({ "panX": 0, "panY": 0, "zoom": 1 }));
        obj.insert("schemaVersion".into(), json!(1));
    }
    value
}
