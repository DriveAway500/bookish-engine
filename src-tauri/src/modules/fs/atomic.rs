use std::fmt;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::modules::error::{MosaicError, MosaicResult};

/// Every atomic temp file starts with this prefix (filtered by scan and watcher).
pub const TEMP_PREFIX: &str = ".mosaic-tmp-";

fn io(path: &Path, e: std::io::Error) -> MosaicError {
    MosaicError::io_from(Some(path.to_path_buf()), e)
}

/// BLAKE3 digest. Displayed, debugged and serialized as 64-char lowercase hex.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Blake3Hash([u8; 32]);

impl Blake3Hash {
    /// Raw digest bytes.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Wraps raw bytes.
    pub fn from_bytes(b: [u8; 32]) -> Self {
        Self(b)
    }

    /// Lowercase hex form.
    pub fn to_hex(&self) -> String {
        let mut s = String::with_capacity(64);
        for b in self.0 {
            s.push_str(&format!("{b:02x}"));
        }
        s
    }

    /// Parses the 64-char hex form.
    pub fn from_hex(s: &str) -> MosaicResult<Self> {
        let bad = || MosaicError::internal(format!("invalid hash hex: {s:?}"));
        if s.len() != 64 || !s.is_ascii() {
            return Err(bad());
        }
        let mut out = [0u8; 32];
        for (slot, chunk) in out.iter_mut().zip(s.as_bytes().chunks(2)) {
            let pair = std::str::from_utf8(chunk).map_err(|_| bad())?;
            *slot = u8::from_str_radix(pair, 16).map_err(|_| bad())?;
        }
        Ok(Self(out))
    }
}

impl fmt::Display for Blake3Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Debug for Blake3Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Blake3Hash({})", self.to_hex())
    }
}

impl Serialize for Blake3Hash {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Blake3Hash {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Blake3Hash::from_hex(&s).map_err(serde::de::Error::custom)
    }
}

/// Hashes a byte slice.
pub fn hash_bytes(bytes: &[u8]) -> Blake3Hash {
    Blake3Hash(*blake3::hash(bytes).as_bytes())
}

/// Streaming hash of a file (64 KiB buffer).
pub fn hash_file(path: &Path) -> MosaicResult<Blake3Hash> {
    let mut f = File::open(path).map_err(|e| io(path, e))?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| io(path, e))?;
        if n == 0 {
            break;
        }
        hasher.update(buf.get(..n).unwrap_or_default());
    }
    Ok(Blake3Hash(*hasher.finalize().as_bytes()))
}

/// Writes `content` atomically: temp file in the destination directory, fsync,
/// permission carry-over, rename, parent fsync (Unix). Creates missing parents.
pub fn write_atomic(path: &Path, content: &[u8]) -> MosaicResult<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    fs::create_dir_all(&parent).map_err(|e| io(&parent, e))?;

    let mut tmp = tempfile::Builder::new()
        .prefix(TEMP_PREFIX)
        .tempfile_in(&parent)
        .map_err(|e| io(&parent, e))?;
    tmp.write_all(content).map_err(|e| io(path, e))?;
    tmp.flush().map_err(|e| io(path, e))?;
    tmp.as_file().sync_all().map_err(|e| io(path, e))?;

    if let Ok(meta) = fs::metadata(path) {
        // Best effort: keep the permissions the author had on the file.
        let _ = fs::set_permissions(tmp.path(), meta.permissions());
    }

    tmp.persist(path).map_err(|e| io(path, e.error))?;

    #[cfg(unix)]
    {
        if let Ok(dir) = File::open(&parent) {
            let _ = dir.sync_all();
        }
    }
    Ok(())
}

/// What `path` is, without following a final symlink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Probe {
    /// Nothing there.
    Missing,
    /// A regular file.
    File {
        /// Size in bytes.
        size: u64,
        /// Modification time.
        modified: std::time::SystemTime,
    },
    /// A directory.
    Dir,
    /// A symlink or special file.
    Other,
}

/// Classifies `path` (symlinks are reported as [`Probe::Other`]).
pub fn probe(path: &Path) -> MosaicResult<Probe> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => Ok(Probe::Dir),
        Ok(m) if m.is_file() => Ok(Probe::File {
            size: m.len(),
            modified: m.modified().unwrap_or(std::time::UNIX_EPOCH),
        }),
        Ok(_) => Ok(Probe::Other),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Probe::Missing),
        Err(e) => Err(io(path, e)),
    }
}

/// Size and modification time of a file (follows symlinks).
pub fn file_meta(path: &Path) -> MosaicResult<(u64, std::time::SystemTime)> {
    let m = fs::metadata(path).map_err(|e| io(path, e))?;
    Ok((m.len(), m.modified().unwrap_or(std::time::UNIX_EPOCH)))
}

/// Whether the directory at `path` has no entries.
pub fn dir_is_empty(path: &Path) -> MosaicResult<bool> {
    let mut it = fs::read_dir(path).map_err(|e| io(path, e))?;
    Ok(it.next().is_none())
}

/// `std::fs::canonicalize` with a typed error.
pub fn canonicalize(path: &Path) -> MosaicResult<PathBuf> {
    fs::canonicalize(path).map_err(|e| io(path, e))
}

/// `create_dir_all`.
pub fn create_dir(path: &Path) -> MosaicResult<()> {
    fs::create_dir_all(path).map_err(|e| io(path, e))
}

/// Renames `from` to `to`; refuses to overwrite. Creates `to`'s parent.
pub fn rename_path(from: &Path, to: &Path) -> MosaicResult<()> {
    if fs::symlink_metadata(to).is_ok() {
        return Err(MosaicError::AlreadyExists {
            path: to.to_path_buf(),
        });
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
    }
    fs::rename(from, to).map_err(|e| io(from, e))
}

/// Sends `path` to the OS trash. Never falls back to permanent deletion (P4).
/// A path that is already gone is treated as success (idempotent).
pub fn remove_path(path: &Path) -> MosaicResult<()> {
    if fs::symlink_metadata(path).is_err() {
        return Ok(());
    }
    trash::delete(path).map_err(|e| MosaicError::Io {
        path: Some(path.to_path_buf()),
        message: format!("could not move to trash: {e}"),
        kind: std::io::ErrorKind::Other,
    })
}

/// Symlink defense: canonicalizes `root` and the deepest existing ancestor of
/// `target`, failing with `InvalidPath` if `target` would escape `root`.
pub fn ensure_within_root(root: &Path, target: &Path) -> MosaicResult<()> {
    let canon_root = fs::canonicalize(root).map_err(|e| io(root, e))?;
    let mut probe: &Path = target;
    loop {
        if fs::symlink_metadata(probe).is_ok() {
            break;
        }
        match probe.parent() {
            Some(p) => probe = p,
            None => break,
        }
    }
    let canon = fs::canonicalize(probe).map_err(|_| MosaicError::InvalidPath {
        reason: format!("cannot resolve {probe:?}"),
    })?;
    if canon.starts_with(&canon_root) {
        Ok(())
    } else {
        Err(MosaicError::InvalidPath {
            reason: format!("{target:?} escapes the project root"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_known_vector_and_hex_round_trip() {
        let h = hash_bytes(b"");
        assert_eq!(
            h.to_hex(),
            "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
        );
        assert_eq!(Blake3Hash::from_hex(&h.to_hex()).expect("hex"), h);
        assert!(Blake3Hash::from_hex("zz").is_err());
        let j = serde_json::to_string(&h).expect("ser");
        assert_eq!(serde_json::from_str::<Blake3Hash>(&j).expect("de"), h);
    }

    #[test]
    fn hash_file_matches_hash_bytes() {
        let dir = tempfile::tempdir().expect("tmp");
        let p = dir.path().join("f.bin");
        let data = vec![7u8; 200_000];
        fs::write(&p, &data).expect("write");
        assert_eq!(hash_file(&p).expect("hash"), hash_bytes(&data));
    }

    #[test]
    fn write_atomic_complete_and_no_temp_left() {
        let dir = tempfile::tempdir().expect("tmp");
        let p = dir.path().join("sub/dir/a.md");
        write_atomic(&p, b"hello").expect("write");
        assert_eq!(fs::read(&p).expect("read"), b"hello");
        write_atomic(&p, b"world!").expect("overwrite");
        assert_eq!(fs::read(&p).expect("read"), b"world!");
        let leftovers: Vec<_> = fs::read_dir(p.parent().expect("parent"))
            .expect("ls")
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with(TEMP_PREFIX))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn write_atomic_preserves_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("tmp");
        let p = dir.path().join("a.md");
        fs::write(&p, "x").expect("w");
        fs::set_permissions(&p, fs::Permissions::from_mode(0o640)).expect("chmod");
        write_atomic(&p, b"y").expect("w");
        let mode = fs::metadata(&p).expect("m").permissions().mode() & 0o777;
        assert_eq!(mode, 0o640);
    }

    #[test]
    fn rename_refuses_to_overwrite() {
        let dir = tempfile::tempdir().expect("tmp");
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        fs::write(&a, "1").expect("w");
        fs::write(&b, "2").expect("w");
        assert!(matches!(
            rename_path(&a, &b),
            Err(MosaicError::AlreadyExists { .. })
        ));
        assert_eq!(fs::read_to_string(&b).expect("r"), "2");
        let c = dir.path().join("new/dir/c");
        rename_path(&a, &c).expect("rename");
        assert!(c.exists() && !a.exists());
    }

    #[test]
    fn remove_missing_is_ok_and_never_permanent_on_failure() {
        let dir = tempfile::tempdir().expect("tmp");
        assert!(remove_path(&dir.path().join("nope")).is_ok());
        let f = dir.path().join("keep.md");
        fs::write(&f, "x").expect("w");
        // Either it went to the trash (file gone) or it failed and the file is intact.
        match remove_path(&f) {
            Ok(()) => assert!(!f.exists()),
            Err(_) => assert!(f.exists()),
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlink_escape_is_rejected() {
        let root = tempfile::tempdir().expect("root");
        let outside = tempfile::tempdir().expect("outside");
        std::os::unix::fs::symlink(outside.path(), root.path().join("link")).expect("symlink");
        assert!(ensure_within_root(root.path(), &root.path().join("link/x.md")).is_err());
        assert!(ensure_within_root(root.path(), &root.path().join("ok/x.md")).is_ok());
        assert!(ensure_within_root(root.path(), &root.path().join("a.md")).is_ok());
    }
}
