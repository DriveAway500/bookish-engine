use std::path::Path;

use serde::ser::{Serialize, SerializeStruct, Serializer};
use serde_json::{json, Value};

use super::types::MosaicError;

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

impl MosaicError {
    fn details(&self) -> Value {
        match self {
            Self::Io { path, kind, .. } => json!({
                "path": path.as_deref().map(slash),
                "kind": format!("{kind:?}"),
            }),
            Self::InvalidMetadata { folder, .. } => json!({ "folder": slash(folder) }),
            Self::NotFound { path } | Self::AlreadyExists { path } | Self::NotAProject { path } => {
                json!({ "path": slash(path) })
            }
            Self::Git { operation, .. } => json!({ "operation": operation }),
            Self::Conflict { path, kind } => json!({ "path": slash(path), "kind": kind }),
            Self::AuthRequired { remote } => json!({ "remote": remote }),
            Self::InvalidPath { .. }
            | Self::Unsupported { .. }
            | Self::NoProjectOpen
            | Self::Export { .. }
            | Self::Internal { .. } => Value::Null,
        }
    }
}

impl Serialize for MosaicError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut st = serializer.serialize_struct("MosaicError", 3)?;
        st.serialize_field("code", self.code())?;
        st.serialize_field("message", &self.to_string())?;
        st.serialize_field("details", &self.details())?;
        st.end()
    }
}

#[cfg(test)]
mod tests {
    use std::io::ErrorKind;
    use std::path::PathBuf;

    use serde_json::Value;

    use super::super::types::{ConflictKind, MosaicError};

    type Case = (MosaicError, &'static str, Option<&'static str>);

    fn all() -> Vec<Case> {
        vec![
            (
                MosaicError::io_from(
                    Some("a/b".into()),
                    std::io::Error::from(ErrorKind::NotFound),
                ),
                "IO",
                Some("path"),
            ),
            (
                MosaicError::InvalidPath { reason: "x".into() },
                "INVALID_PATH",
                None,
            ),
            (
                MosaicError::InvalidMetadata {
                    folder: "f".into(),
                    reason: "x".into(),
                },
                "INVALID_METADATA",
                Some("folder"),
            ),
            (MosaicError::not_found("p"), "NOT_FOUND", Some("path")),
            (
                MosaicError::AlreadyExists { path: "p".into() },
                "ALREADY_EXISTS",
                Some("path"),
            ),
            (
                MosaicError::Unsupported { reason: "x".into() },
                "UNSUPPORTED",
                None,
            ),
            (MosaicError::git("commit", "boom"), "GIT", Some("operation")),
            (
                MosaicError::Conflict {
                    path: PathBuf::from("p"),
                    kind: ConflictKind::DirtyVsExternal,
                },
                "CONFLICT",
                Some("kind"),
            ),
            (
                MosaicError::NotAProject { path: "p".into() },
                "NOT_A_PROJECT",
                Some("path"),
            ),
            (MosaicError::NoProjectOpen, "NO_PROJECT_OPEN", None),
            (
                MosaicError::AuthRequired {
                    remote: "origin".into(),
                },
                "AUTH_REQUIRED",
                Some("remote"),
            ),
            (MosaicError::Export { reason: "x".into() }, "EXPORT", None),
            (MosaicError::internal("x"), "INTERNAL", None),
        ]
    }

    #[test]
    fn every_variant_has_code_and_details_shape() {
        for (err, code, key) in all() {
            let v: Value = serde_json::to_value(&err).expect("serializes");
            assert_eq!(v["code"], code);
            assert_eq!(v["message"], err.to_string());
            match key {
                Some(k) => assert!(v["details"].get(k).is_some(), "{code} missing {k}"),
                None => assert!(v["details"].is_null(), "{code} details must be null"),
            }
            let s = serde_json::to_string(&err).expect("string");
            assert!(serde_json::from_str::<Value>(&s).is_ok());
        }
    }

    #[test]
    fn io_details_use_slashes_and_kind_name() {
        let e = MosaicError::io_from(
            Some(PathBuf::from("a\\b")),
            std::io::Error::from(ErrorKind::PermissionDenied),
        );
        let v = serde_json::to_value(&e).expect("v");
        assert_eq!(v["details"]["path"], "a/b");
        assert_eq!(v["details"]["kind"], "PermissionDenied");
    }

    #[test]
    fn error_is_send_sync_static() {
        fn assert_bounds<T: Send + Sync + 'static>() {}
        assert_bounds::<MosaicError>();
    }
}
