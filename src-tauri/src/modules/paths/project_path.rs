use crate::modules::error::{MosaicError, MosaicResult};
use std::borrow::Cow;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize)]
pub struct ProjectPath(PathBuf);

impl ProjectPath {
    pub fn new(raw: impl AsRef<Path>) -> MosaicResult<Self> {
        let raw = raw.as_ref();
        if raw.as_os_str().is_empty() {
            return Err(invalid("path must not be empty"));
        }
        if raw.is_absolute() {
            return Err(invalid("absolute paths are not allowed"));
        }
        if raw.as_os_str().to_string_lossy().contains('\0') {
            return Err(invalid("path contains a NUL byte"));
        }

        let mut normalized = PathBuf::new();
        for component in raw.components() {
            match component {
                Component::CurDir => {}
                Component::ParentDir => return Err(invalid("parent traversal is not allowed")),
                Component::Normal(part) => {
                    if part.to_string_lossy().contains('\0') {
                        return Err(invalid("path contains a NUL byte"));
                    }
                    normalized.push(part);
                }
                Component::RootDir | Component::Prefix(_) => {
                    return Err(invalid("rooted or prefixed paths are not allowed"));
                }
            }
        }

        if normalized.as_os_str().is_empty() {
            return Err(invalid("path must contain at least one component"));
        }
        if normalized.to_str().is_none() {
            return Err(invalid("path must be valid UTF-8"));
        }
        Ok(Self(normalized))
    }

    pub fn resolve(&self, root: &Path) -> PathBuf {
        let resolved = root.join(&self.0);
        // Ignore lexical `.` components while checking containment. This keeps
        // relative roots such as `.` valid without resolving filesystem symlinks.
        let normalized_root = without_current_dir(root);
        let normalized_resolved = without_current_dir(&resolved);
        if !normalized_resolved.starts_with(&normalized_root) {
            return root.to_path_buf();
        }
        resolved
    }

    pub fn parent_folder(&self) -> Option<ProjectPath> {
        self.0.parent().filter(|p| !p.as_os_str().is_empty()).map(|p| Self(p.to_path_buf()))
    }

    pub fn file_name(&self) -> &str {
        self.0.file_name().and_then(|name| name.to_str()).unwrap_or("")
    }

    pub fn extension(&self) -> Option<&str> {
        self.0.extension().and_then(|value| value.to_str())
    }

    pub fn as_path(&self) -> &Path {
        &self.0
    }

    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        self.0.to_string_lossy()
    }

    pub fn is_canvas_metadata(&self) -> bool {
        self.extension() == Some("json")
    }

    pub fn to_canvas_folder(&self) -> Option<ProjectPath> {
        if !self.is_canvas_metadata() {
            return None;
        }
        let parent = self.parent_folder()?;
        let expected = format!("{}.json", parent.file_name());
        (self.file_name() == expected).then_some(parent)
    }

    pub fn starts_with(&self, other: &ProjectPath) -> bool {
        self.0.starts_with(&other.0)
    }

    pub(crate) fn root() -> Self {
        Self(PathBuf::new())
    }

    pub(crate) fn join_file(&self, name: &str) -> MosaicResult<Self> {
        let joined = if self.0.as_os_str().is_empty() {
            PathBuf::from(name)
        } else {
            self.0.join(name)
        };
        Self::new(joined)
    }
}

impl<'de> serde::Deserialize<'de> for ProjectPath {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = <String as serde::Deserialize>::deserialize(deserializer)?;
        Self::new(value).map_err(serde::de::Error::custom)
    }
}

fn without_current_dir(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        if component != Component::CurDir {
            normalized.push(component.as_os_str());
        }
    }
    normalized
}

fn invalid(reason: &str) -> MosaicError {
    MosaicError::InvalidPath { reason: reason.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_normalizes_paths() {
        assert_eq!(ProjectPath::new("a/b.md").unwrap().to_string_lossy(), "a/b.md");
        assert_eq!(ProjectPath::new("./a/./b").unwrap().to_string_lossy(), "a/b");
        assert!(ProjectPath::new("../x").is_err());
        assert!(ProjectPath::new("/etc/passwd").is_err());
        assert!(ProjectPath::new("").is_err());
        assert!(ProjectPath::new("a\0b").is_err());
    }

    #[test]
    fn path_accessors_and_resolution() {
        let path = ProjectPath::new("dir/chapter.md").unwrap();
        assert_eq!(path.file_name(), "chapter.md");
        assert_eq!(path.extension(), Some("md"));
        assert_eq!(path.parent_folder().unwrap().to_string_lossy(), "dir");
        assert_eq!(path.resolve(Path::new("/tmp/book")), PathBuf::from("/tmp/book/dir/chapter.md"));
        assert_eq!(ProjectPath::new("a.md").unwrap().resolve(Path::new(".")), PathBuf::from("./a.md"));
        assert_eq!(path.as_path(), Path::new("dir/chapter.md"));
    }

    #[test]
    fn canvas_metadata_mapping() {
        let path = ProjectPath::new("characters/characters.json").unwrap();
        assert!(path.is_canvas_metadata());
        assert_eq!(path.to_canvas_folder().unwrap().to_string_lossy(), "characters");
        assert!(ProjectPath::new("root.json").unwrap().to_canvas_folder().is_none());
        assert!(ProjectPath::new("x.txt").unwrap().to_canvas_folder().is_none());
    }

    #[test]
    fn starts_with_is_component_wise() {
        let base = ProjectPath::new("book").unwrap();
        assert!(ProjectPath::new("book/chapter.md").unwrap().starts_with(&base));
        assert!(!ProjectPath::new("books/chapter.md").unwrap().starts_with(&base));
    }

    #[test]
    fn serde_revalidates_values() {
        assert!(serde_json::from_str::<ProjectPath>("\"../escape\"").is_err());
    }
}
