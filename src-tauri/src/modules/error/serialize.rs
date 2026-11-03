use super::types::MosaicError;
use serde::ser::{Serialize, SerializeStruct, Serializer};

impl Serialize for MosaicError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let (code, details) = match self {
            MosaicError::Io { path, kind, .. } => (
                "IO",
                serde_json::json!({ "path": path, "kind": format!("{kind:?}") }),
            ),
            MosaicError::InvalidPath { .. } => ("INVALID_PATH", serde_json::Value::Null),
            MosaicError::InvalidMetadata { folder, .. } => (
                "INVALID_METADATA",
                serde_json::json!({ "folder": folder }),
            ),
            MosaicError::Git { operation, .. } => (
                "GIT",
                serde_json::json!({ "operation": operation }),
            ),
            MosaicError::Conflict { path, kind } => (
                "CONFLICT",
                serde_json::json!({ "path": path, "kind": format!("{kind:?}") }),
            ),
            MosaicError::NotAProject { path } => (
                "NOT_A_PROJECT",
                serde_json::json!({ "path": path }),
            ),
            MosaicError::AuthRequired { remote } => (
                "AUTH_REQUIRED",
                serde_json::json!({ "remote": remote }),
            ),
            MosaicError::Export { .. } => ("EXPORT", serde_json::Value::Null),
            MosaicError::Internal { .. } => ("INTERNAL", serde_json::Value::Null),
        };

        let mut state = serializer.serialize_struct("MosaicError", 3)?;
        state.serialize_field("code", code)?;
        state.serialize_field("message", &self.to_string())?;
        state.serialize_field("details", &details)?;
        state.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::error::ConflictKind;
    use std::path::PathBuf;

    fn assert_shape(error: MosaicError, code: &str, expected_details: serde_json::Value) {
        let value = serde_json::to_value(&error).expect("serializes");
        assert_eq!(value["code"], code);
        assert!(value["message"].is_string());
        assert_eq!(value["details"], expected_details);
        let encoded = serde_json::to_string(&error).expect("valid JSON");
        let _: serde_json::Value = serde_json::from_str(&encoded).expect("round trip JSON");
    }

    #[test]
    fn serializes_all_variants() {
        assert_shape(
            MosaicError::Io {
                path: Some(PathBuf::from("a.txt")),
                message: "denied".into(),
                kind: std::io::ErrorKind::PermissionDenied,
            },
            "IO",
            serde_json::json!({"path":"a.txt", "kind":"PermissionDenied"}),
        );
        assert_shape(
            MosaicError::InvalidPath { reason: "bad".into() },
            "INVALID_PATH",
            serde_json::Value::Null,
        );
        assert_shape(
            MosaicError::InvalidMetadata {
                folder: PathBuf::from("docs"),
                reason: "bad schema".into(),
            },
            "INVALID_METADATA",
            serde_json::json!({"folder":"docs"}),
        );
        assert_shape(
            MosaicError::Git { operation: "commit".into(), message: "failed".into() },
            "GIT",
            serde_json::json!({"operation":"commit"}),
        );
        assert_shape(
            MosaicError::Conflict { path: PathBuf::from("a.md"), kind: ConflictKind::DirtyVsExternal },
            "CONFLICT",
            serde_json::json!({"path":"a.md", "kind":"DirtyVsExternal"}),
        );
        assert_shape(
            MosaicError::NotAProject { path: PathBuf::from("/tmp/nope") },
            "NOT_A_PROJECT",
            serde_json::json!({"path":"/tmp/nope"}),
        );
        assert_shape(
            MosaicError::AuthRequired { remote: "origin".into() },
            "AUTH_REQUIRED",
            serde_json::json!({"remote":"origin"}),
        );
        assert_shape(
            MosaicError::Export { reason: "bad output".into() },
            "EXPORT",
            serde_json::Value::Null,
        );
        assert_shape(
            MosaicError::Internal { message: "unexpected".into() },
            "INTERNAL",
            serde_json::Value::Null,
        );
    }
}
