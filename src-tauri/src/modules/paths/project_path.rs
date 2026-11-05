use std::borrow::Cow;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::modules::error::{MosaicError, MosaicResult};

const MAX_COMPONENT_BYTES: usize = 255;
const MAX_TOTAL_BYTES: usize = 1024;
const FORBIDDEN_CHARS: &[char] = &['<', '>', ':', '"', '|', '?', '*'];
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

fn invalid(reason: impl Into<String>) -> MosaicError {
    MosaicError::InvalidPath {
        reason: reason.into(),
    }
}

/// A normalized, validated path relative to the project root.
///
/// The internal form is always `/`-joined (portable, P7). The empty path is the
/// project root and is only constructible through [`ProjectPath::root`].
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProjectPath(PathBuf);

impl ProjectPath {
    /// Validates and normalizes `raw`.
    pub fn new(raw: impl AsRef<Path>) -> MosaicResult<Self> {
        let s = raw
            .as_ref()
            .to_str()
            .ok_or_else(|| invalid("path is not valid UTF-8"))?;
        let s = s.replace('\\', "/");
        if s.is_empty() {
            return Err(invalid("path is empty"));
        }
        if s.starts_with('/') {
            return Err(invalid("absolute paths are not allowed"));
        }
        let mut parts: Vec<&str> = Vec::new();
        for comp in s.split('/') {
            if comp.is_empty() || comp == "." {
                continue;
            }
            if comp == ".." {
                return Err(invalid("`..` is not allowed"));
            }
            Self::check_component(comp)?;
            parts.push(comp);
        }
        if parts.is_empty() {
            return Err(invalid("path is empty"));
        }
        let joined = parts.join("/");
        if joined.len() > MAX_TOTAL_BYTES {
            return Err(invalid("path is too long"));
        }
        Ok(Self(PathBuf::from(joined)))
    }

    fn check_component(comp: &str) -> MosaicResult<()> {
        if comp.len() > MAX_COMPONENT_BYTES {
            return Err(invalid("path component is too long"));
        }
        if comp.chars().any(|c| c.is_control()) {
            return Err(invalid("control characters are not allowed"));
        }
        if comp.chars().any(|c| FORBIDDEN_CHARS.contains(&c)) {
            return Err(invalid(format!(
                "`{comp}` contains a character that is invalid on Windows"
            )));
        }
        if comp.ends_with('.') || comp.ends_with(' ') {
            return Err(invalid(format!("`{comp}` ends with a dot or space")));
        }
        if comp.eq_ignore_ascii_case(".git") {
            return Err(invalid("`.git` is reserved"));
        }
        let stem = comp.split('.').next().unwrap_or(comp);
        if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(stem)) {
            return Err(invalid(format!("`{comp}` is a reserved name on Windows")));
        }
        Ok(())
    }

    /// The project root as a directory target.
    pub fn root() -> Self {
        Self(PathBuf::new())
    }

    /// Whether this is the project root.
    pub fn is_root(&self) -> bool {
        self.0.as_os_str().is_empty()
    }

    /// Absolute path under `root`. Lexical check only; symlinks are `fs`'s job.
    pub fn resolve(&self, root: &Path) -> PathBuf {
        if self.is_root() {
            return root.to_path_buf();
        }
        let mut out = root.to_path_buf();
        for c in self.0.components() {
            out.push(c.as_os_str());
        }
        if out.starts_with(root) {
            out
        } else {
            // Unreachable for validated paths; fall back to the root itself.
            root.to_path_buf()
        }
    }

    /// Concatenates two project paths.
    pub fn join(&self, rel: &ProjectPath) -> ProjectPath {
        if self.is_root() {
            return rel.clone();
        }
        if rel.is_root() {
            return self.clone();
        }
        ProjectPath(PathBuf::from(format!(
            "{}/{}",
            self.to_string_lossy(),
            rel.to_string_lossy()
        )))
    }

    /// Removes `base` (component-wise). `None` when `base` is not a prefix.
    pub fn strip_prefix(&self, base: &ProjectPath) -> Option<ProjectPath> {
        if base.is_root() {
            return Some(self.clone());
        }
        let rest = self.0.strip_prefix(&base.0).ok()?;
        let s = rest.to_str()?;
        Some(ProjectPath(PathBuf::from(s.replace('\\', "/"))))
    }

    /// Parent folder; `None` for the root, `Some(root())` for top-level entries.
    pub fn parent_folder(&self) -> Option<ProjectPath> {
        if self.is_root() {
            return None;
        }
        match self.to_string_lossy().rsplit_once('/') {
            Some((parent, _)) => Some(ProjectPath(PathBuf::from(parent))),
            None => Some(ProjectPath::root()),
        }
    }

    /// Last component, or `""` for the root.
    pub fn file_name(&self) -> &str {
        self.0.file_name().and_then(|n| n.to_str()).unwrap_or("")
    }

    /// File extension without the dot.
    pub fn extension(&self) -> Option<&str> {
        self.0.extension().and_then(|e| e.to_str())
    }

    /// Borrow as a std path (always `/`-joined).
    pub fn as_path(&self) -> &Path {
        &self.0
    }

    /// `/`-joined string form.
    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        self.0.to_string_lossy()
    }

    /// `<folder>/<folder>.json` with extension exactly `json`.
    pub fn is_canvas_metadata(&self) -> bool {
        if self.extension() != Some("json") {
            return false;
        }
        let stem = match self.0.file_stem().and_then(|s| s.to_str()) {
            Some(s) => s,
            None => return false,
        };
        match self.parent_folder() {
            Some(p) if !p.is_root() => p.file_name() == stem,
            _ => false,
        }
    }

    /// The canvas folder when this is a canvas metadata file.
    pub fn to_canvas_folder(&self) -> Option<ProjectPath> {
        if self.is_canvas_metadata() {
            self.parent_folder()
        } else {
            None
        }
    }

    /// Metadata file of a canvas folder (`None` for the root).
    pub fn canvas_metadata_for(folder: &ProjectPath) -> Option<ProjectPath> {
        if folder.is_root() {
            return None;
        }
        let name = folder.file_name();
        Some(ProjectPath(PathBuf::from(format!(
            "{}/{}.json",
            folder.to_string_lossy(),
            name
        ))))
    }

    /// Component-wise prefix test (`ab/c` does not start with `a`).
    pub fn starts_with(&self, other: &ProjectPath) -> bool {
        self.0.starts_with(&other.0)
    }
}

impl fmt::Display for ProjectPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_lossy())
    }
}

impl Serialize for ProjectPath {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string_lossy())
    }
}

impl TryFrom<String> for ProjectPath {
    type Error = MosaicError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        // Wire form of the root is the empty string.
        if value.is_empty() {
            return Err(invalid("path is empty"));
        }
        ProjectPath::new(value)
    }
}

impl<'de> Deserialize<'de> for ProjectPath {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        ProjectPath::try_from(s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> ProjectPath {
        ProjectPath::new(s).expect("valid path")
    }

    #[test]
    fn rejects_bad_inputs() {
        for bad in [
            "../x",
            "a/../b",
            "/etc/passwd",
            "C:\\x",
            "",
            ".",
            "a/.git/config",
            ".GIT",
            "CON",
            "a/nul.txt",
            "a\0b",
            "a\nb",
            "a:b",
            "a?b",
            "dir./x",
            "x ",
            "a<b",
        ] {
            assert!(ProjectPath::new(bad).is_err(), "{bad:?} should be rejected");
        }
        assert!(ProjectPath::new("a".repeat(256)).is_err());
        assert!(ProjectPath::new(vec!["a"; 600].join("/")).is_err());
    }

    #[test]
    fn normalizes() {
        assert_eq!(p("./a/./b").to_string_lossy(), "a/b");
        assert_eq!(p("a\\b").to_string_lossy(), "a/b");
        assert_eq!(p("a//b/").to_string_lossy(), "a/b");
        assert_eq!(p(".gitignore").to_string_lossy(), ".gitignore");
    }

    #[test]
    fn root_and_parents() {
        let r = ProjectPath::root();
        assert!(r.is_root());
        assert_eq!(r.file_name(), "");
        assert_eq!(r.parent_folder(), None);
        assert_eq!(p("a").parent_folder(), Some(ProjectPath::root()));
        assert_eq!(p("a/b/c.md").parent_folder(), Some(p("a/b")));
        assert_eq!(p("a/b.md").file_name(), "b.md");
        assert_eq!(p("a/b.md").extension(), Some("md"));
    }

    #[test]
    fn join_strip_prefix_resolve() {
        assert_eq!(p("a").join(&p("b/c")), p("a/b/c"));
        assert_eq!(ProjectPath::root().join(&p("x")), p("x"));
        assert_eq!(p("a/b/c").strip_prefix(&p("a")), Some(p("b/c")));
        assert_eq!(p("ab/c").strip_prefix(&p("a")), None);
        let root = Path::new("/tmp/proj");
        assert_eq!(p("a/b").resolve(root), Path::new("/tmp/proj/a/b"));
        assert_eq!(ProjectPath::root().resolve(root), root);
    }

    #[test]
    fn starts_with_is_component_wise() {
        assert!(!p("ab/c").starts_with(&p("a")));
        assert!(p("a/c").starts_with(&p("a")));
        assert!(p("a").starts_with(&ProjectPath::root()));
    }

    #[test]
    fn canvas_metadata_rules() {
        assert!(p("characters/characters.json").is_canvas_metadata());
        assert_eq!(
            p("characters/characters.json").to_canvas_folder(),
            Some(p("characters"))
        );
        assert_eq!(p("root.json").to_canvas_folder(), None);
        assert_eq!(p("a/b.json").to_canvas_folder(), None);
        assert!(!p("a/a.JSON").is_canvas_metadata());
        assert!(p("book/chars/chars.json").is_canvas_metadata());
        assert_eq!(
            ProjectPath::canvas_metadata_for(&p("book/chars")),
            Some(p("book/chars/chars.json"))
        );
        assert_eq!(ProjectPath::canvas_metadata_for(&ProjectPath::root()), None);
    }

    #[test]
    fn serde_round_trip_and_validation() {
        let v = p("a/b.md");
        let s = serde_json::to_string(&v).expect("ser");
        assert_eq!(s, "\"a/b.md\"");
        assert_eq!(serde_json::from_str::<ProjectPath>(&s).expect("de"), v);
        assert!(serde_json::from_str::<ProjectPath>("\"../x\"").is_err());
    }

    #[test]
    fn works_as_json_map_key() {
        let mut m = std::collections::BTreeMap::new();
        m.insert(p("a.md"), 1);
        let s = serde_json::to_string(&m).expect("ser");
        assert_eq!(s, r#"{"a.md":1}"#);
        let back: std::collections::BTreeMap<ProjectPath, i32> =
            serde_json::from_str(&s).expect("de");
        assert_eq!(back, m);
    }
}
