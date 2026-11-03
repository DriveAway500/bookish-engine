# MosaicPlus — Rust/Tauri v2 backend: master implementation brief

## 0. Operating rules (read first)

You are a senior Rust engineer implementing the ENTIRE backend of MosaicPlus, a
Tauri v2 desktop app (React + TypeScript frontend) for writers. Implement the
modules in the order given in §3, one at a time.

1. **This brief is the contract.** Signatures here are authoritative; other
   modules are written against them. If you believe a contract is wrong or
   impossible, do NOT silently change it: apply the smallest fix, and record
   what and why in `src-tauri/DECISIONS.md`.
2. **Per-module quality gate** before starting the next module:
   `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
3. **No panics in non-test code**: no `unwrap`, `expect`, `panic!`, `unreachable!`,
   unchecked indexing. (Exception: the single `expect` on `tauri::Builder::build` in `lib.rs`.)
   `#![forbid(unsafe_code)]` crate-wide.
4. Implement only the backend. No frontend code. Do not implement a module's
   dependencies; use their contracts from this brief.
5. Every public item has a `///` doc comment. Every module has unit tests;
   cross-module behavior has tests in `src-tauri/tests/`.

## 1. Product context and the invariants it imposes

MosaicPlus lets writers assemble books as visual canvases. A **folder is a
canvas**, each **`.md` file is a piece**, and each canvas folder has ONE
metadata file named after the folder (`characters/characters.json`) with piece
positions/sizes/collapsed state, labeled connections, and view state. The
project is a **real Git repository**. Saving is automatic (debounced);
**versioning (commit) is manual and never automatic**. Export concatenates
pieces into Markdown/DOCX. The app is offline-first; sync is plain Git.

Invariants the backend must guarantee:

- **P1 Files are the source of truth.** No database. Only app-level data (recent projects) lives outside the project, in the OS config dir.
- **P2 The app never creates structure on its own.** It writes canvas metadata only when the author creates/edits a canvas. It never renames, never infers chapters, never adds pieces by itself.
- **P3 Never auto-commit.** Canvas drags are autosaved to disk but touch Git only when the author commits.
- **P4 Never lose the author's work.** Atomic writes only; never overwrite an external edit (drift check); delete goes to the OS trash; restore first snapshots the working tree; files that are not valid UTF-8 are never written back.
- **P5 Real Git, standard format.** No custom sync, no custom history.
- **P6 Human-readable, diff-friendly files.** Pretty-printed JSON, sorted keys, trailing newline, LF endings.
- **P7 Portable projects.** Persisted paths always use `/`; names that are invalid on Windows are rejected on every OS (a repo cloned elsewhere must open).
- **P8 Offline-first.** The network is touched only by explicit clone/push/pull.

## 2. Stack, layout, conventions

- Tauri v2, Rust 2021. One crate in `src-tauri/` (lib name `mosaicplus_lib`; `main.rs` only calls `mosaicplus_lib::run()`).
- Layout: `src/lib.rs` (composition root) and `src/modules/{error,paths,fs,canvas,persist,store,git,export,project,ipc}/`, each with `mod.rs` re-exporting its public API.
- Crates (verify current stable versions with `cargo add`): `thiserror`, `serde` (derive), `serde_json`, `blake3`, `tempfile`, `ignore`, `notify`, `notify-debouncer-full`, `trash`, `git2`, `dashmap`, `parking_lot`, `docx-rs`, `pulldown-cmark`, `tracing`, `tracing-subscriber`, `ts-rs` (optional, feature `bindings`), `tokio` (features `rt-multi-thread, sync, time, macros`), `tauri` (v2). Dev: `tempfile`, `tokio` test macros.
- **Serialization to the frontend**: structs/enums use `#[serde(rename_all = "camelCase")]`; timestamps cross IPC as `u64` milliseconds since epoch (convert `SystemTime` in DTOs); `ProjectPath` serializes as a `/`-joined string; hashes as hex strings. Every type that crosses IPC also derives `ts_rs::TS` under `#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]`, exporting to `../src/bindings/`. A test `export_bindings` must generate them.
- **Derives rule**: every public data type derives `Debug, Clone` (and `PartialEq` when its fields allow), plus `Serialize` (and `Deserialize` if it is an input), unless stated otherwise.
- **Blocking policy**: all `fs`, `git2`, and hashing work is blocking. Sync modules stay sync; async callers (`persist`, `project`, `ipc`) must run it via `tokio::task::spawn_blocking`.
- **Locking policy**: never hold a `DashMap` guard or lock while sending on a channel, emitting an event, or calling another module; copy what you need, drop the guard, then act. Use `parking_lot` locks (no poisoning). Ignore `broadcast::send` errors (no receivers).
- Logging: `tracing` macros allowed everywhere except `error`; only `lib.rs` installs a subscriber.

## 3. Architecture and implementation order

| Module | May import | Notes |
|---|---|---|
| `error` | — | leaf |
| `paths` | error | |
| `fs` | error, paths | ONLY module touching the filesystem (plus `project/recent.rs` via `fs::write_atomic`) |
| `canvas` | error, paths | PURE: no I/O |
| `persist` | error, paths, fs | |
| `store` | error, paths, fs, canvas, persist | in-memory source of truth |
| `git` | error, paths, canvas | never sees the store |
| `export` | error, paths, store, canvas, fs | read-only on project |
| `project` | all of the above | orchestrator, no Tauri |
| `ipc` | error, paths, store, canvas, project, export, git (types only) | ONLY module importing `tauri` |
| `lib.rs` | ipc, tauri, tokio | composition root |

Order: error → paths → fs → canvas → persist → store → git → export → project → ipc → lib.rs.
Add `tests/architecture.rs`: scan `src/modules/<m>/**/*.rs` for `crate::modules::<x>` and `use tauri` and fail on any import not allowed by this table.

If this brief is sliced across parallel agents, give each agent its module's section plus the "Public API" blocks of the modules it may import.

---

## 4.1 `error`

```rust
pub type MosaicResult<T> = Result<T, MosaicError>;

#[derive(Debug, thiserror::Error)]
pub enum MosaicError {
    #[error("I/O error: {message}")]                    Io { path: Option<PathBuf>, message: String, kind: std::io::ErrorKind },
    #[error("invalid path: {reason}")]                  InvalidPath { reason: String },
    #[error("invalid canvas metadata in {folder:?}: {reason}")] InvalidMetadata { folder: PathBuf, reason: String },
    #[error("not found: {path:?}")]                     NotFound { path: PathBuf },            // NEW
    #[error("already exists: {path:?}")]                AlreadyExists { path: PathBuf },       // NEW
    #[error("unsupported: {reason}")]                   Unsupported { reason: String },        // NEW (too large / not UTF-8 / read-only)
    #[error("git error during {operation}: {message}")] Git { operation: String, message: String },
    #[error("conflict at {path:?}: {kind:?}")]          Conflict { path: PathBuf, kind: ConflictKind },
    #[error("not a project: {path:?}")]                 NotAProject { path: PathBuf },         // directory missing / not a directory
    #[error("no project is open")]                      NoProjectOpen,                         // NEW
    #[error("authentication required for {remote}")]    AuthRequired { remote: String },
    #[error("export failed: {reason}")]                 Export { reason: String },
    #[error("internal error: {message}")]               Internal { message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictKind { DirtyVsExternal, DeletedExternally }
```

This is the closed set of variants; no other module adds variants. `MosaicError` must be `Send + Sync + 'static` (assert in a test).

**Serialization** (manual `impl Serialize`, in `serialize.rs`): `{ "code", "message", "details" }`.
`message` = the `Display` output. `details` is a JSON object with the machine-usable fields (paths as lossy `/`-strings, `ErrorKind` as its `Debug` name string) or `null` when there are none; free-text reasons live only in `message`.

| Variant | code | details |
|---|---|---|
| Io | `IO` | `{path, kind}` |
| InvalidPath | `INVALID_PATH` | null |
| InvalidMetadata | `INVALID_METADATA` | `{folder}` |
| NotFound | `NOT_FOUND` | `{path}` |
| AlreadyExists | `ALREADY_EXISTS` | `{path}` |
| Unsupported | `UNSUPPORTED` | null |
| Git | `GIT` | `{operation}` |
| Conflict | `CONFLICT` | `{path, kind}` (kind camelCase) |
| NotAProject | `NOT_A_PROJECT` | `{path}` |
| NoProjectOpen | `NO_PROJECT_OPEN` | null |
| AuthRequired | `AUTH_REQUIRED` | `{remote}` |
| Export | `EXPORT` | null |
| Internal | `INTERNAL` | null |

Codes never change. Also provide: `fn code(&self) -> &'static str`, `io_from(path: Option<PathBuf>, e: io::Error)`, `git(operation, impl Display)`, `internal(impl Into<String>)`, `not_found(impl Into<PathBuf>)`.
Files: `mod.rs`, `types.rs`, `serialize.rs`. Crates: `thiserror, serde, serde_json` only.
Tests: one per variant (code + details shape), `to_string` valid JSON for all, `Send+Sync` assertion.

## 4.2 `paths`

```rust
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]   // Ord is required by BTreeMap users
pub struct ProjectPath(PathBuf);   // manual Serialize (string) / Deserialize via TryFrom<String> → validates!

impl ProjectPath {
    pub fn new(raw: impl AsRef<Path>) -> MosaicResult<Self>;
    pub fn root() -> Self;                       // the project root as a directory; only valid as a directory target
    pub fn is_root(&self) -> bool;
    pub fn resolve(&self, root: &Path) -> PathBuf;
    pub fn join(&self, rel: &ProjectPath) -> ProjectPath;
    pub fn strip_prefix(&self, base: &ProjectPath) -> Option<ProjectPath>;
    pub fn parent_folder(&self) -> Option<ProjectPath>;   // None for root; Some(root()) for top-level entries
    pub fn file_name(&self) -> &str;             // "" for root
    pub fn extension(&self) -> Option<&str>;
    pub fn as_path(&self) -> &Path;
    pub fn to_string_lossy(&self) -> Cow<'_, str>;
    pub fn is_canvas_metadata(&self) -> bool;
    pub fn to_canvas_folder(&self) -> Option<ProjectPath>;
    pub fn canvas_metadata_for(folder: &ProjectPath) -> Option<ProjectPath>;  // folder/<name>.json; None for root
    pub fn starts_with(&self, other: &ProjectPath) -> bool;   // component-wise
}
pub struct DirEntry { pub path: ProjectPath, pub kind: EntryKind, pub size: u64, pub modified: SystemTime }
pub enum EntryKind { File, Dir }   // Copy
```

Rules for `new`:
- Reject: empty, absolute, any `Prefix`/`RootDir` component (drive letters, UNC), any `..`, NUL/control characters, non-UTF-8, components longer than 255 bytes, total longer than 1024 bytes.
- Reject for portability (P7): components containing `<>:"|?*` or `\` after separator normalization, ending in `.` or space, or equal (case-insensitive) to Windows reserved names (`CON, PRN, AUX, NUL, COM1–9, LPT1–9`).
- Reject any component equal (case-insensitive) to `.git` — the frontend must never be able to write inside it.
- Normalize: drop `.` components, collapse separators, accept `\` as a separator input on every OS. Internal form is `/`-joined components.
- `resolve(root)` joins and re-checks lexically that the result stays under `root`; never calls `canonicalize` (symlink defense belongs to `fs::ensure_within_root`).
- `is_canvas_metadata()`: extension is exactly `json` AND the file stem equals the parent folder's name (`characters/characters.json`). Root-level `.json` files are never canvas metadata. `to_canvas_folder()` returns the parent in that case, else `None`.

Files: `mod.rs`, `project_path.rs`, `dir_entry.rs`. Crates: `std`, `serde`.
Tests: every method; rejection cases (`../x`, `/etc/passwd`, `C:\x`, `""`, `a/.git/config`, `CON`, NUL); `./a/./b` → `a/b`; `a\b` → `a/b`; component-wise `starts_with` (`ab/c` does not start with `a`); JSON deserialization of `"../x"` fails; `to_canvas_folder` on `characters/characters.json` → `characters`, on `root.json` and `a/b.json` → `None`.

## 4.3 `fs`

The only module allowed to touch the disk. Blocking API.

```rust
pub const TEMP_PREFIX: &str = ".mosaic-tmp-";     // every atomic temp file starts with this

pub fn write_atomic(path: &Path, content: &[u8]) -> MosaicResult<()>;   // creates missing parent dirs
pub fn create_dir(path: &Path) -> MosaicResult<()>;                     // create_dir_all
pub fn rename_path(from: &Path, to: &Path) -> MosaicResult<()>;         // AlreadyExists if `to` exists
pub fn remove_path(path: &Path) -> MosaicResult<()>;                    // OS trash via `trash`; on failure return Io, NEVER fall back to permanent delete
pub fn ensure_within_root(root: &Path, target: &Path) -> MosaicResult<()>; // canonicalize root and the deepest existing ancestor of target; InvalidPath if it escapes (symlink defense)
pub fn hash_file(path: &Path) -> MosaicResult<Blake3Hash>;              // streaming, 64 KiB buffer
pub fn hash_bytes(bytes: &[u8]) -> Blake3Hash;
pub fn read_with_limit(path: &Path, max_bytes: u64) -> MosaicResult<ReadResult>;
pub fn scan_tree(root: &Path, opts: &ScanOptions) -> MosaicResult<Vec<DirEntry>>;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Blake3Hash([u8; 32]);   // Debug/Display/Serialize as 64-char hex; Deserialize from hex
impl Blake3Hash { pub fn as_bytes(&self)->&[u8;32]; pub fn from_bytes(b:[u8;32])->Self; pub fn to_hex(&self)->String; pub fn from_hex(s:&str)->MosaicResult<Self>; }

pub struct ReadResult { pub content: String, pub encoding: Encoding, pub hash: Blake3Hash, pub size: u64, pub modified: SystemTime }
pub enum Encoding { Utf8, LossyUtf8, Binary }   // Copy, PartialEq
pub struct ScanOptions { pub respect_gitignore: bool, pub max_depth: Option<usize> }

pub enum FsEvent { Modified(PathBuf), Created(PathBuf), Removed(PathBuf), Renamed{from:PathBuf,to:PathBuf}, Bulk }
pub struct WatcherHandle(/* private */);
impl WatcherHandle { pub fn start(root:&Path, tx: tokio::sync::mpsc::Sender<FsEvent>) -> MosaicResult<Self>; pub fn stop(self); }
```

Rules:
- `write_atomic`: `NamedTempFile` (prefix `TEMP_PREFIX`) in the destination directory → write → `sync_all` → preserve the existing file's permissions → `persist` → on Unix `fsync` the parent dir. Never write in place.
- `read_with_limit`: `stat` first; if size > `max_bytes` → `Unsupported{reason:"file exceeds max size"}`; also read with `take(max_bytes+1)` to defend against growth. The hash is ALWAYS over the raw bytes. Classification: any NUL in the first 8 KiB, or > 5% control bytes (excluding `\t \n \r \x0C`) → `Binary` with empty `content`; else strict UTF-8 → `Utf8` (keep BOM and CRLF untouched, so the round-trip is lossless); else lossy decode → `LossyUtf8`. Empty file → `Utf8`.
- `scan_tree`: use `ignore::WalkBuilder` only (drop `walkdir`): `follow_links(false)`, `hidden(false)`, `require_git(false)`, `git_ignore(opts.respect_gitignore)`, always skip `.git/` and entries starting with `TEMP_PREFIX`, skip non-UTF-8 names. Return both files and directories (empty folders must show), root excluded, `ProjectPath`s relative to root, sorted by path for determinism.
- Watcher: `notify` + `notify-debouncer-full`, 400 ms. Filter `.git/` and temp files. The callback runs on a foreign thread → forward with `try_send`/`blocking_send` (never `.await`). More than 64 events in one window, or any watcher overflow/error → one `Bulk`. Dropping the handle stops the watcher.

Tests: kill-safety (destination is either absent or the complete content; no temp file left after success; temp file lives in the same dir), UTF-8/lossy/binary/too-large classification and CRLF/BOM round-trip hash, scan skips `.git` and temp files and honors `.gitignore` (also without a git repo), symlink escape rejected by `ensure_within_root`, `rename_path` refuses to overwrite, fixed input → fixed hex, watcher `Modified` within 2 s and `Bulk` on a burst of 100 files.

## 4.4 `canvas` (pure)

```rust
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

pub struct CanvasMeta { pub folder: ProjectPath, pub schema_version: u32,
    pub pieces: BTreeMap<ProjectPath, PieceLayout>, pub connections: Vec<Connection>, pub view_state: ViewState }
pub struct PieceLayout { pub x: f64, pub y: f64, pub w: f64, pub h: f64, pub collapsed: bool }
pub struct Connection { pub id: u64, pub from: ProjectPath, pub to: ProjectPath, pub label: String }  // id < 2^53 (JS-safe)
pub struct ViewState { pub pan_x: f64, pub pan_y: f64, pub zoom: f64 }

impl CanvasMeta {
    pub fn new(folder: ProjectPath) -> Self;                       // empty canvas, zoom 1
    pub fn from_json(bytes: &[u8], folder: ProjectPath) -> MosaicResult<Self>;
    pub fn to_json(&self) -> MosaicResult<Vec<u8>>;
    pub fn validate(&self) -> MosaicResult<()>;                    // structural, no I/O
    pub fn dangling(&self, exists: &dyn Fn(&ProjectPath) -> bool) -> Vec<ProjectPath>;
    pub fn pieces(&self) -> impl Iterator<Item = &ProjectPath>;
    pub fn connections(&self) -> &[Connection];
}

#[derive(Serialize)] pub struct CanvasDiff { pub added_pieces, pub removed_pieces, pub moved: Vec<PieceMove>, pub connections_added: Vec<Connection>, pub connections_removed: Vec<Connection> }
pub struct PieceMove { pub path: ProjectPath, pub from: (f64, f64), pub to: (f64, f64) }
pub fn diff_canvases(a: &CanvasMeta, b: &CanvasMeta) -> CanvasDiff;
```

**On-disk format (P6, P7)** — a separate private `CanvasFileV1` struct, camelCase, with piece paths **relative to the canvas folder** (so renaming the folder never invalidates the file; `from_json`/`to_json` convert to/from root-relative `ProjectPath`s using `folder`). The in-memory `CanvasMeta` (root-relative) is also what crosses IPC.

```json
{
  "schemaVersion": 1,
  "pieces": { "john.md": { "x": 0, "y": 0, "w": 320, "h": 240, "collapsed": false } },
  "connections": [ { "id": 1, "from": "john.md", "to": "anna.md", "label": "sister" } ],
  "viewState": { "panX": 0, "panY": 0, "zoom": 1 }
}
```

Rules:
- `to_json`: always `CURRENT_SCHEMA_VERSION`; deterministic and human-readable: `serde_json::to_vec_pretty` + trailing `\n`, pieces in `BTreeMap` order, connections sorted by `id`.
- `from_json`: parse `schemaVersion` (absent ⇒ v0), run the migration chain in `migrate.rs` (one `fn vN_to_vN+1` per step, so v2 can be added without API changes), return the current version. Version > current → `InvalidMetadata`. Malformed JSON → `InvalidMetadata` with a useful reason.
- **v0 (define it for the migration test)**: no `schemaVersion`, no `viewState`, connections without `id`. Migration assigns ids 1..n in order and a default view state.
- `validate`: all numbers finite; `w, h > 0`; `zoom > 0`; connection ids unique; every connection `from`/`to` is a key of `pieces`. **Labels may be empty** (arrows without a label are legitimate; the product calls labels "free") but are limited to 500 chars. Violations → `InvalidMetadata`.
- `dangling(exists)`: pieces whose files do not exist. Loading tolerates dangling pieces (a pull may delete a file); saving a canvas with dangling pieces is rejected by the store.
- `diff_canvases`: ignores `view_state`; pieces by path; "moved" iff `(x, y)` differs; connections compared by `(from, to, label)`.

Tests: round-trip; byte-identical output across two serializations; NaN/∞, dangling connection, duplicate ids, zoom ≤ 0 rejected; empty label accepted; v0 → v1 migration; future version rejected; relative↔root-relative path conversion; diff on a hand-built pair.

## 4.5 `persist` (write-behind worker)

```rust
pub enum PersistCommand {
    Write { path: ProjectPath, snapshot: Arc<String>, content_hash: Blake3Hash, expected_disk_hash: Option<Blake3Hash> }, // None = file must not exist yet
    CreateDir { path: ProjectPath },
    Rename { from: ProjectPath, to: ProjectPath },
    Delete { path: ProjectPath },
    Flush { ack: oneshot::Sender<MosaicResult<()>> },
}
pub trait PersistCallback: Send + Sync + 'static {   // must not block; called from the worker task
    fn on_saved(&self, path: ProjectPath, hash: Blake3Hash);
    fn on_error(&self, error: PersistError);
}
#[derive(Debug, Clone)] pub struct PersistError { pub path: Option<ProjectPath>, pub kind: PersistErrorKind, pub message: String }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)] pub enum PersistErrorKind { WriteFailed, DriftDetected, OperationFailed, Cancelled }
pub struct PersistOptions { pub verify_on_write: bool, pub max_retries: u32, pub debounce: Duration, pub max_wait: Duration }
// Default: verify_on_write true, max_retries 2, debounce 500 ms, max_wait 3 s

pub struct PersistWorker(/* private */);
impl PersistWorker {
    pub fn spawn(root: PathBuf, rx: mpsc::Receiver<PersistCommand>, callback: Arc<dyn PersistCallback>, opts: PersistOptions) -> Self;
    pub async fn flush(&self) -> MosaicResult<()>;
    pub async fn shutdown(self) -> MosaicResult<()>;
}
```

Rules:
- The worker task owns `rx`. It also owns an internal control channel used by `flush(&self)` (so `flush` works without the caller's `Sender`): on a control flush, first drain `rx` with `try_recv`, then process everything, then ack. A `PersistCommand::Flush` received through `rx` behaves the same.
- **Coalescing + debounce**: pending writes are keyed by path; a new `Write` replaces snapshot/hash and keeps the OLDEST `expected_disk_hash`. A write becomes due at `min(last_seen + debounce, first_seen + max_wait)`; due writes run in FIFO order of first-received. Flush/shutdown bypass the debounce.
- **Barrier**: `CreateDir`, `Rename`, `Delete` first execute all pending writes (preserves ordering), then run. `Delete` of a path drops its pending write. Never reorder across a barrier.
- **Drift check** (`verify_on_write`): the worker keeps `last_written: HashMap<ProjectPath, Blake3Hash>`. Expected disk state = `last_written[path]` if present, else the command's `expected_disk_hash`. Before writing: if the file exists and `hash_file != expected` (or expected is `None` but the file exists) → `on_error(DriftDetected)`, skip the write, forget `last_written[path]`, do not retry. Missing file with `Some(expected)` → write normally. On success: `last_written[path] = content_hash`, `on_saved(path, content_hash)`.
- Before any disk operation call `fs::ensure_within_root(root, abs_path)`.
- Retries: `WriteFailed` only (not drift), up to `max_retries`, 50 ms backoff; then `on_error(WriteFailed)`. Rename/Delete/CreateDir failures → `OperationFailed`.
- All `fs` calls run in `spawn_blocking`.
- `Flush` acks `Ok(())` only if every operation since the previous flush succeeded; otherwise the first error.
- `shutdown`: final flush, await ack, end the loop, await the task. Dropping the worker without `shutdown` aborts without writing and reports `Cancelled` for pending paths.
- Testability: the worker talks to the disk through a `pub(crate) trait FileIo` (default `RealFs`) so tests can count `write_atomic` calls.

Tests (temp dir; recording `Mutex<Vec<_>>` callback; `tokio::time::pause`): 3 writes to one path → exactly 1 write with the latest snapshot; debounce and `max_wait`; flush resolves only after completion; drift → file untouched + `DriftDetected`; two consecutive writes do NOT false-positive drift (the `last_written` race); Write→Rename keeps order; Write→Delete drops the write; retry then `WriteFailed`; shutdown waits.

## 4.6 `store` (in-memory source of truth)

```rust
impl ProjectState {
    pub fn new(root: PathBuf, persist_tx: mpsc::Sender<PersistCommand>, events_tx: broadcast::Sender<DomainEvent>) -> Arc<Self>;

    // reads — never touch the disk
    pub fn read_file(&self, path: &ProjectPath) -> Option<String>;
    pub fn file_snapshot(&self, path: &ProjectPath) -> Option<FileEntrySnapshot>;
    pub fn list_dir(&self, dir: &ProjectPath) -> Vec<DirEntry>;
    pub fn tree(&self) -> Vec<DirEntry>;
    pub fn get_canvas(&self, folder: &ProjectPath) -> Option<CanvasMeta>;
    pub fn load_canvas(&self, folder: &ProjectPath) -> MosaicResult<CanvasMeta>;   // NotFound / InvalidMetadata
    pub fn contains(&self, path: &ProjectPath) -> bool;

    // writes — mutate memory, enqueue persistence, return immediately
    pub fn write_file(&self, path: &ProjectPath, content: String) -> MosaicResult<()>;
    pub fn create_file(&self, path: &ProjectPath) -> MosaicResult<()>;     // AlreadyExists if present; parent must exist (NotFound)
    pub fn create_dir(&self, path: &ProjectPath) -> MosaicResult<()>;
    pub fn rename(&self, from: &ProjectPath, to: &ProjectPath) -> MosaicResult<()>;   // files AND folders (recursive in memory)
    pub fn delete(&self, path: &ProjectPath) -> MosaicResult<()>;                      // files AND folders
    pub fn save_canvas(&self, folder: &ProjectPath, meta: CanvasMeta) -> MosaicResult<()>;
    pub fn resolve_conflict(&self, path: &ProjectPath, resolution: Resolution) -> MosaicResult<()>;

    // lifecycle (called by `project`)
    pub fn populate(&self, entries: Vec<PopulatedEntry>) -> MosaicResult<()>;   // upsert as CLEAN (clears dirty/conflict)
    pub fn retain_paths(&self, keep: &HashSet<ProjectPath>);                    // drop entries no longer on disk
    pub fn set_tree(&self, entries: Vec<DirEntry>);
    pub fn on_persist_completed(&self, path: &ProjectPath, hash: Blake3Hash);
    pub fn on_persist_error(&self, error: PersistError);
    pub fn on_fs_event(&self, event: FsEvent) -> MosaicResult<()>;
    pub fn reconcile(&self) -> MosaicResult<ReconcileReport>;
    pub fn resync_persist_queue(&self);                                          // re-enqueue dirty entries whose enqueue hit a full channel

    // counters
    pub fn dirty_summary(&self) -> DirtySummary;
    pub fn set_uncommitted(&self, count: usize);
}
pub enum Resolution { KeepMine, TakeTheirs }
pub struct PopulatedEntry { pub path, pub content: String, pub hash: Blake3Hash, pub encoding: Encoding, pub modified: SystemTime, pub size: u64 }
pub struct FileEntrySnapshot { pub path, pub content: String, pub on_disk_hash: Blake3Hash, pub dirty: bool, pub conflicted: bool, pub read_only: bool }
pub struct DirtySummary { pub pending_writes: usize, pub in_flight: usize }
pub struct ReconcileReport { pub scanned: usize, pub drift_resolved: usize, pub conflicts: usize }

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum DomainEvent {
    FileSaved { path }, SaveFailed { path: Option<ProjectPath>, kind: PersistErrorKind, message: String },   // NEW
    ExternalChange { path, kind: ExternalKind }, Conflict { path, kind: ConflictKind },
    DirtyChanged { count: usize }, UncommittedChanged { count: usize }, TreeChanged,
}
pub enum ExternalKind { Modified, Created, Removed }
```

Internal state (per file): `content: Arc<String>`, `content_hash` (of memory), `on_disk_hash`, `size`, `modified`, `state: Clean | Dirty | Conflicted`, `in_flight`, `mode: Editable | ReadOnly(reason)`. Storage: `DashMap<ProjectPath, FileEntry>` for files; a parsed-canvas cache `DashMap<folder, CanvasMeta>` derived from the metadata file's entry (metadata JSON files are ordinary entries, so conflict detection covers them); the tree is an `RwLock<BTreeMap<ProjectPath, DirEntry>>` updated incrementally.

Rules:
- **Counters are derived from state transitions, not blind increments**: `DirtyChanged{count}` fires only on Clean→Dirty / Dirty→Clean transitions of entries (coalesced writes must not drift the count).
- `write_file`: reject `ReadOnly` entries with `Unsupported` (entries loaded as `LossyUtf8`/`Binary`/too large are read-only — P4). Update content and hash, mark Dirty, enqueue `Write{ snapshot, content_hash: hash_bytes(content), expected_disk_hash: Some(entry.on_disk_hash) (None for a never-saved new file) }` with `try_send`. On `Full`, keep the entry dirty/`needs_enqueue` (`resync_persist_queue` retries); on `Closed` → `Internal`. A Conflicted entry accepts memory edits but does NOT enqueue until resolved.
- `create_file` / `create_dir` / `rename` / `delete`: mutate memory (folders recursively), emit `TreeChanged`, enqueue `Write`/`CreateDir`/`Rename`/`Delete`. Renaming a canvas folder also renames its metadata file inside (`<new>/<old>.json → <new>/<new>.json`, second `Rename` command) and re-keys the canvas cache; the JSON content is unchanged because it is folder-relative. Paths and root-checks: reject operating on `ProjectPath::root()`.
- `save_canvas`: `meta.validate()`, then `meta.dangling(|p| self.contains(p))` must be empty (else `InvalidMetadata`); serialize with `to_json`; update cache + the metadata entry; enqueue `Write` for `ProjectPath::canvas_metadata_for(folder)`; emit `TreeChanged` if the metadata file is new. Saving never triggers anything in Git (P3).
- `on_persist_completed(path, hash)`: if `hash == entry.content_hash` → `on_disk_hash = hash`, state Clean, emit `FileSaved` + `DirtyChanged`; else (newer edits exist) → only update `on_disk_hash`, stay Dirty, still emit `FileSaved`. Clear `in_flight`.
- `on_persist_error`: emit `SaveFailed`. For `DriftDetected` also mark the entry `Conflicted` and emit `Conflict(DirtyVsExternal)`.
- `on_fs_event`: convert absolute paths with `strip_prefix(root)` → `ProjectPath::new`; ignore anything outside the root, `.git`, temp files, and entries with `in_flight`. Hashing runs via `fs::hash_file`. The decision lives in `conflict.rs` as a **pure function** over `(state, memory_hash, old_disk_hash, new_disk_hash | Missing)`:

| Situation | Action |
|---|---|
| new disk hash == `on_disk_hash` | no-op (our own write or a touch) |
| new disk hash == memory hash | adopt silently, mark Clean |
| Clean and disk changed | load from disk (`fs::read_with_limit`), emit `ExternalChange(Modified)` |
| Dirty and disk changed to something else | emit `Conflict(DirtyVsExternal)`, mark Conflicted, do NOT touch memory |
| Missing and Clean | remove entry, emit `ExternalChange(Removed)` + `TreeChanged` |
| Missing and Dirty | emit `Conflict(DeletedExternally)`, mark Conflicted |
| Unknown path appears | add entry/tree node, emit `ExternalChange(Created)` + `TreeChanged` |

  `Bulk` → no-op (the project module calls `reconcile`). Emit each conflict once per transition, not on every event.
- `resolve_conflict`: `KeepMine` → clear Conflicted, set `on_disk_hash` to the current disk hash (or `None` if deleted), re-enqueue a `Write` with that expected hash. `TakeTheirs` → reload from disk (or remove entry if deleted), mark Clean, emit `ExternalChange`.
- `reconcile`: `fs::scan_tree` + for each loaded file compare `(size, modified)` with the recorded values and hash ONLY if they differ; apply the same decision table; update the tree (emit `TreeChanged` if it changed); count `scanned`, `drift_resolved`, `conflicts`.
- `populate`: a canvas JSON that fails to parse does NOT fail `populate`; `load_canvas` returns `InvalidMetadata` for it.
- `read_file` and the other reads never call `fs`.

Tests (use a test channel pair; root can point to a non-existent directory to prove reads never touch the disk): the whole decision table; write→completed cycle; coalesced writes keep the count consistent; stale `on_persist_completed` keeps Dirty; read-only enforcement; folder rename/delete recursion plus metadata file rename; `Full` channel then `resync_persist_queue`; `resolve_conflict` both ways; `reconcile.conflicts` equals the number of conflicting files; `save_canvas` rejects dangling pieces.

## 4.7 `git`

Blocking API behind a trait (callers use `spawn_blocking`). Operates on the working tree on disk, never on the store.

```rust
pub trait GitBackend: Send + Sync {
    fn open_or_init(&self, root: &Path) -> MosaicResult<()>;
    fn status(&self) -> MosaicResult<GitStatus>;
    fn commit(&self, message: &str, author: &Author) -> MosaicResult<CommitInfo>;
    fn log(&self, limit: usize, offset: usize) -> MosaicResult<Vec<CommitInfo>>;
    fn diff(&self, from: &CommitId, to: &CommitId) -> MosaicResult<DiffResult>;
    fn file_history(&self, path: &ProjectPath) -> MosaicResult<Vec<CommitInfo>>;
    fn blame(&self, path: &ProjectPath, range: Option<LineRange>) -> MosaicResult<Vec<BlameLine>>;
    fn checkout_parallel(&self, commit: &CommitId, dest: &Path) -> MosaicResult<()>;
    fn restore(&self, commit: &CommitId) -> MosaicResult<()>;
    fn clone_repo(&self, url: &str, dest: &Path, auth: GitAuth) -> MosaicResult<()>;   // renamed: `clone` collides with Clone
    fn push(&self, remote: &str, auth: GitAuth) -> MosaicResult<PushReport>;
    fn pull(&self, remote: &str, auth: GitAuth) -> MosaicResult<PullReport>;
}
```
DTOs (all `Serialize`, `Clone`, `Debug`): `CommitId(pub String)` (+`PartialEq, Eq, Hash`, `Deserialize`), `CommitInfo{id, short_id, message, author, timestamp: i64 /*unix s*/}`, `Author{name,email}`, `GitStatus{branch:Option<String>, modified, added, deleted, untracked: Vec<ProjectPath>}` with `fn total(&self)->usize`, `DiffResult{files}`, `FileDiff{path, textual: String, canvas: Option<CanvasDiff>}`, `BlameLine`, `LineRange`, `PushReport`, `PullReport{updated, commits_pulled, conflicts}`, `GitAuth { SshAgent, SshKey{key_path}, Token{token}, None }` — **no `Serialize`, and a custom `Debug` that redacts the token**. `CredentialsProvider { fn load(&self, remote:&str)->MosaicResult<GitAuth> }`. `Git2Backend::{new(), with_credentials(Arc<dyn CredentialsProvider>)}`, `StatusCache` as in the original contract (`new()->Arc`, `get`, `invalidate`, `refresh(&dyn GitBackend)`).

Rules:
- `Git2Backend` is `Send + Sync`: `git2::Repository` is not `Sync`, so store only the root path (`RwLock<Option<PathBuf>>`) and **open the repository per operation**.
- `open_or_init`: open, else `Repository::init` with initial branch `main`. Append `.mosaic-tmp-*` to `.git/info/exclude` (unversioned, non-invasive) if missing. Never create or modify `.gitignore` (P2).
- `status`: `StatusOptions` with untracked + recurse untracked dirs; map to `ProjectPath`s, skipping invalid ones.
- `commit`: stage everything (`add_all` + `update_all` so deletions are staged); if nothing changed, return the last commit (idempotent); if there is no HEAD and nothing to commit → `Git{operation:"commit", message:"nothing to commit"}`. Empty message → `Git` error. Use `author` for author and committer.
- `diff`: textual unified patch per file with rename detection (skip binary content, say so in `textual`). For every changed path with `is_canvas_metadata()`, parse both sides from the blobs via `CanvasMeta::from_json(bytes, folder)` (a missing side = `CanvasMeta::new(folder)`) and attach `diff_canvases`. If either side fails to parse, `canvas = None` and the textual diff still returns (never fail the whole diff).
- `checkout_parallel`: **do not use `Repository::worktree`** (it registers metadata inside `.git`). Check out the commit's tree into `dest` with `CheckoutBuilder::target_dir(dest)` using `checkout_tree` (no HEAD/index/working-tree change in the main repo). `dest` must not exist or be empty (else `AlreadyExists`).
- `restore(commit)`: (1) write a **safety snapshot** — a commit object of the current working tree stored at `refs/mosaic/pre-restore/<unix-ts>` without moving HEAD or the branch; (2) force-checkout the commit's tree into the working directory and remove tracked files absent from it; **do not move HEAD, do not create a commit** (P3: the author decides whether to commit the restored state). The caller reloads the store.
- `push`: current branch to `remote`; `commits_pushed` = commits ahead. No such remote → `Git` error. `pull`: fetch + fast-forward when possible, else merge. Refuse with a `Git` error when the working tree has uncommitted changes. On merge conflicts: **abort** (`cleanup_state`, restore the working tree) and return `PullReport{updated:false, conflicts:[…]}`; never leave the repo mid-merge.
- Auth: precedence = explicit `auth` if not `GitAuth::None`, else `provider.load(remote)` (called exactly once per remote operation). Token → `Cred::userpass_plaintext("x-access-token", token)`. **The credentials callback must count attempts and fail after 2** (git2 otherwise retries forever) → map to `AuthRequired{remote}`. Never write credentials to disk; `Git2Backend` does not link `keyring`.
- `log(limit, offset)` via revwalk (time-sorted); `file_history` walks commits whose tree entry for the path changed (follow renames best-effort); `blame` via `blame_file` with optional range.

Files: `backend.rs` (trait, DTOs, provider), `git2_impl.rs`, `status_cache.rs`, `diff.rs`.
Tests (temp repo): init → untracked → commit → clean status → log has 1; commit with nothing → same commit; diff with textual + `CanvasDiff` for a canvas JSON; `checkout_parallel` leaves the main tree untouched and creates no `.git/worktrees`; `restore` writes the safety ref and leaves HEAD in place; pull against a local bare repo (fast-forward, diverge-with-conflict → aborted cleanly); credentials provider invoked once; `StatusCache` get/invalidate/refresh.

## 4.8 `export`

```rust
pub enum ExportSource { Folder(ProjectPath), ExplicitOrder(Vec<ProjectPath>) }
pub enum ExportFormat { Markdown, Docx }
pub enum ExportOrdering { Connections, Spatial, Alphabetical }   // NEW, default Connections
pub struct ExportOptions { pub source: ExportSource, pub format: ExportFormat, pub ordering: ExportOrdering,
    pub include_toc: bool, pub number_chapters: bool, pub output: PathBuf }
pub struct ExportReport { pub documents: usize, pub total_bytes: u64, pub warnings: Vec<ExportWarning> }
pub enum ExportWarning { MissingDocument(ProjectPath), EmptyCanvas(ProjectPath), SkippedNonMarkdown(ProjectPath), CycleBroken(ProjectPath) }
pub fn export(state: &ProjectState, opts: &ExportOptions) -> MosaicResult<ExportReport>;
pub fn resolve_order(state: &ProjectState, source: &ExportSource, ordering: ExportOrdering) -> MosaicResult<(Vec<ProjectPath>, Vec<ExportWarning>)>;
```

Rules:
- Reads come from the store (so unsaved edits are included). Missing canvas → `NotFound`/`Export`. `output` inside `.git` is rejected; the file is written with `fs::write_atomic`; `total_bytes` is the size written.
- `resolve_order(Folder(f))`: pieces that are `.md` files (others → `SkippedNonMarkdown`; none left → `EmptyCanvas(f)`).
  - `Connections`: topological order over connections, starting from pieces with no incoming connection; every tie and every disconnected component is ordered deterministically by `(y, x, path)`; cycles are broken at the piece with the smallest `(y, x, path)` and reported as `CycleBroken`.
  - `Spatial`: reading order by `(y, x, path)` (natural for a visual canvas). `Alphabetical`: by path.
  - Note: connection labels are free-form, so `Connections` is only meaningful for canvases whose arrows mean "next"; hence the explicit ordering option.
- `ExplicitOrder`: as given; `MissingDocument` for paths absent from the store.
- Markdown: documents joined by `\n\n---\n\n`. Chapter numbering prefixes only top-level `# ` headings (**ignore lines inside fenced code blocks**) with `Chapter N: `. TOC: first heading of each doc (else the file stem), GitHub-style slug anchors with `-1`, `-2` de-duplication.
- DOCX: `docx_rs`; parse Markdown with `pulldown-cmark` and map headings, paragraphs, emphasis/strong, lists, block quotes, horizontal rules to Word styles (do not emit literal `#`/`*`). One section/page break per document; optional TOC and numbering.

Tests: topological/spatial/alphabetical order, cycle and disconnected cases, missing/empty/skipped warnings, TOC anchors with duplicate headings, `#` inside a code fence not numbered, DOCX starts with `PK\x03\x04`, re-reads with `docx_rs`, contains no literal `#`, report counts/bytes.

## 4.9 `project` (orchestrator, no Tauri)

```rust
pub struct ProjectHandle(/* private; Send + Sync; interior Mutex<Option<Inner>> */);
impl ProjectHandle {
    pub async fn open(root: PathBuf, events_tx: broadcast::Sender<DomainEvent>) -> MosaicResult<Self>;
    pub async fn create(root: PathBuf, events_tx: broadcast::Sender<DomainEvent>) -> MosaicResult<Self>;
    pub async fn close(&self) -> MosaicResult<()>;          // CHANGED: &self + idempotent (it lives inside Arc)
    pub fn state(&self) -> &Arc<ProjectState>;
    pub fn git(&self) -> &Arc<dyn GitBackend>;
    pub async fn commit(&self, message: &str, author: Author) -> MosaicResult<CommitInfo>;
    pub async fn flush(&self) -> MosaicResult<()>;
    pub async fn checkout_parallel(&self, commit: &CommitId) -> MosaicResult<PathBuf>;
    pub async fn restore(&self, commit: &CommitId) -> MosaicResult<()>;
    pub async fn push(&self, remote: &str, auth: GitAuth) -> MosaicResult<PushReport>;
    pub async fn pull(&self, remote: &str, auth: GitAuth) -> MosaicResult<PullReport>;
    pub fn status(&self) -> MosaicResult<GitStatus>;
}
pub async fn clone_project(url: &str, dest: &Path, auth: GitAuth) -> MosaicResult<()>;   // NEW: lets `ipc` avoid touching git2
pub struct RecentProject { pub path: PathBuf, pub name: String, pub last_opened: SystemTime }
pub struct RecentProjects(/* private */);
impl RecentProjects { pub fn load(config_dir:&Path)->MosaicResult<Self>; pub fn list(&self)->&[RecentProject];
    pub fn add(&mut self, path: PathBuf, name: String); pub fn remove(&mut self, path: &Path); pub fn save(&self, config_dir:&Path)->MosaicResult<()>; }
```

`open` wiring — build in this order (it resolves the construction cycle): (1) persist channel (capacity 1024); (2) `ProjectState::new(root, persist_tx, events_tx)`; (3) callback struct holding `Arc<ProjectState>`: `on_saved` → `state.on_persist_completed` + mark git status stale; `on_error` → `state.on_persist_error`; (4) `PersistWorker::spawn(root, rx, callback, PersistOptions::default())`; (5) in `spawn_blocking`: `scan_tree` (respect_gitignore = true), read every `.md` and canvas-metadata `.json` with `read_with_limit` (limit 5 MiB; larger/binary/lossy files still appear in the tree and are loaded read-only), `state.populate`, `state.set_tree`; (6) `git.open_or_init`; (7) start the watcher (channel 1024) and a forwarder task running `state.on_fs_event` in `spawn_blocking`; a `Bulk` triggers a (coalesced) `reconcile`; (8) background loops with `MissedTickBehavior::Delay` and a cancellation token: `reconcile` every 30 s (skip while `in_flight > 0`), `state.resync_persist_queue()` every 1 s, and the **git status refresher**: when the status is stale (set on `FileSaved`, fs events, commit/push/pull/restore), wait 2 s of quiet, `cache.refresh` and `state.set_uncommitted(status.total())` — this is what keeps the "N changes not yet versioned" indicator alive; also refresh on a 10 s tick if invalidated.
`open` requires an existing directory (`NotAProject` otherwise); it does not require an existing repo (open or init). `create` requires a non-existent or empty directory (`AlreadyExists` otherwise), creates it, skips the scan.

Composite operations (all git calls in `spawn_blocking`):
- `close`: cancel loops → `flush` → `watcher.stop()` → `worker.shutdown()`; second call is a no-op.
- `commit`: reject an empty message; `flush` FIRST, then `git.commit`, invalidate cache, refresh status, `set_uncommitted(status.total())` (not a blind 0).
- `checkout_parallel`: flush, then `git.checkout_parallel` into a **sibling** directory of the project root, `"<project name> (version <short_id>)"` (never inside the root, so the watcher/scan never see it); return it; if it already exists, return it as is.
- `restore`: flush; `git.restore`; then re-scan; for every file whose hash differs from the store (or is new) `populate`; `retain_paths` the remaining set; `set_tree`; emit `TreeChanged`; refresh the git status.
- `push`: flush, `git.push`, invalidate cache. `pull`: flush, `git.pull`, invalidate cache, then `reconcile` and merge any store conflicts into the returned `PullReport`.
- `status`: `cache.get()` or `cache.refresh(...)`. `flush`: `worker.flush()`.
- `RecentProjects`: dedupe by path, newest first, cap 20, saved as pretty JSON with `fs::write_atomic`; a corrupt or missing file yields an empty list (never an error that blocks startup).

Tests (integration, temp dirs): open a dir with `.md` files → store populated, watcher and worker running; write via the store → flush → commit → the commit contains the file; restore a previous commit → store content equals the restored content and deleted files disappear; external edit on a clean file → `ExternalChange`; external edit while dirty → `Conflict`; `close` drains writes and is idempotent; uncommitted counter updates after typing (without any commit); recent-projects round trip and corrupt-file tolerance.

## 4.10 `ipc` (the only module importing Tauri)

```rust
pub struct AppState(/* RwLock<Option<Arc<ProjectHandle>>>, events_tx, parking_lot Mutex<RecentProjects>, config_dir */);
impl AppState {
    pub fn new(events_tx: broadcast::Sender<DomainEvent>, config_dir: PathBuf) -> Self;   // CHANGED: config_dir
    pub fn require_project(&self) -> MosaicResult<Arc<ProjectHandle>>;                    // NoProjectOpen
    pub fn set_project(&self, handle: Arc<ProjectHandle>);
    pub fn take_project(&self) -> Option<Arc<ProjectHandle>>;                             // CHANGED: Arc (handles are shared)
    pub fn events_tx(&self) -> broadcast::Sender<DomainEvent>;
    pub fn recent(&self) -> parking_lot::MutexGuard<'_, RecentProjects>;                  // never hold across `.await`
}
pub fn register_commands<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R>;   // only `.invoke_handler(generate_handler![...])`; state is managed in lib.rs
pub fn spawn_event_bridge<R: tauri::Runtime>(app: tauri::AppHandle<R>, rx: broadcast::Receiver<DomainEvent>);
```

Every command is `#[tauri::command] async fn ... -> Result<T, MosaicError>` (async commands with borrowed `State` must return `Result`). Thin: parse (`ProjectPath::new(&s)?`; `""`/`"."` for a directory arg means `ProjectPath::root()`), `state.require_project()?`, delegate, map to a DTO. Rust params are snake_case (JS sends camelCase). Blocking calls (`export_*`, `git_*` not already async) via `spawn_blocking`. `project_open`/`project_create` first close any open project, then add it to recent projects.

| Command | Args → Return |
|---|---|
| `project_open` / `project_create` | `path` → `ProjectInfoDto{name, path, branch}` |
| `project_close`, `project_flush` | → `()` |
| `project_dirty_summary` | → `DirtySummary` |
| `project_recent_list` / `project_recent_remove(path)` | → `Vec<RecentProjectDto>` / `()` |
| `project_tree` | → `Vec<DirEntryDto>` |
| `file_read` | `path` → `FileDto{path, content, dirty, conflicted, readOnly}`; missing → `NotFound` |
| `file_write(path, content)`, `file_create(path)`, `file_delete(path)`, `file_rename(from,to)` | → `()` |
| `file_list` | `dir` → `Vec<DirEntryDto>` |
| `file_resolve_conflict` | `path, resolution` → `()` (NEW) |
| `dir_create` | `path` → `()` (NEW) |
| `canvas_load` / `canvas_create(folder)` / `canvas_save(folder, meta)` | → `CanvasMeta` / `()` / `()`; `canvas_create` (author-initiated) creates the folder if needed and writes an empty `CanvasMeta::new` |
| `git_status` | → `GitStatus` |
| `git_commit(message, author_name, author_email)` | → `CommitInfo` |
| `git_log(limit, offset)`, `git_diff(from, to)`, `git_file_history(path)`, `git_blame(path, start?, end?)` | as in the original table |
| `git_checkout_parallel(commit)` | → `String` (absolute path) |
| `git_restore(commit)` | → `()` |
| `git_clone(url, dest)` | → `()` via `project::clone_project`, auth `GitAuth::None` (provider decides) |
| `git_push(remote)`, `git_pull(remote)` | → `PushReport` / `PullReport` |
| `export_markdown(opts)`, `export_docx(opts)` | `ExportOptionsDto` → `ExportReport` (the command forces the format) |

DTOs (`dto.rs`, camelCase, `ts-rs`): `ProjectInfoDto`, `DirEntryDto{path:String, kind, size, modifiedMs:u64}`, `FileDto`, `RecentProjectDto`, `ExportOptionsDto` (string paths → `ProjectPath::new`).

**Event bridge** (`events.rs`, `use tauri::Emitter`): event names as `pub const`s — `FileSaved`→`file:saved`, `SaveFailed`→`file:save-failed`, `ExternalChange`→`file:external-change`, `Conflict`→`file:conflict`, `DirtyChanged`→`project:dirty-changed`, `UncommittedChanged`→`project:uncommitted-changed`, `TreeChanged`→`project:tree-changed`; payload is the event itself. Loop on `rx.recv()`: `Ok(ev)` → emit (log, never panic, on failure); **`Err(Lagged(_))` → emit `project:resync` and continue** (the frontend reloads tree and counters); `Err(Closed)` → end.

Tests: a table-driven test that every command name appears in a `COMMAND_NAMES` const, in the `generate_handler!` source text, and as a `#[tauri::command]` in `commands/*.rs` (scan with `include_str!`); every command without an open project returns `NO_PROJECT_OPEN`; bridge test with `tauri::test::mock_app()` for each event variant plus the lag case; `export_bindings`.

## 4.11 `src/lib.rs` (composition root)

Imports allowed: `modules::ipc`, `tauri`, `tokio`, `std`. No business logic. Reference implementation (verify against the installed Tauri 2.x API):

```rust
pub mod modules;

use std::sync::{atomic::{AtomicBool, Ordering}, Arc};
use std::time::Duration;
use tauri::{Manager, RunEvent};
use modules::ipc::{register_commands, spawn_event_bridge, AppState};

const EVENT_CHANNEL_CAPACITY: usize = 256;
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (events_tx, events_rx) = tokio::sync::broadcast::channel(EVENT_CHANNEL_CAPACITY);
    let shutting_down = Arc::new(AtomicBool::new(false));
    let exit_allowed = Arc::new(AtomicBool::new(false));

    let builder = register_commands(tauri::Builder::default()).setup(move |app| {
        let config_dir = app.path().app_config_dir()?;
        app.manage(AppState::new(events_tx, config_dir));
        spawn_event_bridge(app.handle().clone(), events_rx);
        Ok(())
    });

    builder
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(move |app_handle, event| {
            if let RunEvent::ExitRequested { code, api, .. } = event {
                // Our own `app.exit(0)` below must pass through (guards against an exit loop).
                if code.is_some() || exit_allowed.load(Ordering::SeqCst) { return; }
                api.prevent_exit();
                if shutting_down.swap(true, Ordering::SeqCst) { return; }   // shutdown already in progress

                let app = app_handle.clone();
                let exit_allowed = exit_allowed.clone();
                tauri::async_runtime::spawn(async move {
                    // Take the Arc first: `State<'_>` borrows `app` and must not live across the spawn.
                    let project = app.state::<AppState>().take_project();
                    if let Some(project) = project {
                        match tokio::time::timeout(SHUTDOWN_TIMEOUT, project.close()).await {
                            Ok(Ok(())) => {}
                            Ok(Err(e)) => eprintln!("mosaicplus: error closing project: {e}"),
                            Err(_) => eprintln!("mosaicplus: shutdown timed out after {SHUTDOWN_TIMEOUT:?}; exiting anyway"),
                        }
                    }
                    exit_allowed.store(true, Ordering::SeqCst);
                    app.exit(0);
                });
            }
        });
}
```

Also: a `capabilities/default.json` granting only `core:default` (events) and `dialog:default` (the frontend uses `tauri-plugin-dialog` to pick folders); NO `fs` plugin — every file access goes through the backend commands. Keep a strict CSP in `tauri.conf.json`. Install the `tracing` subscriber at the top of `run()` only if it adds no import outside the allowed list; otherwise skip it.

## 5. Definition of done

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (unit + `tests/` integration + `tests/architecture.rs`) all pass, on Linux; no platform-specific code paths without `#[cfg]` and a test.
- `cargo test --features bindings export_bindings` regenerates `../src/bindings/*.ts` with no diff after a second run.
- End-to-end scenario passes: create project → create folder + canvas → create/edit pieces → autosave hits disk → commit → edit externally while clean (event) and while dirty (conflict, resolve both ways) → commit → restore older version → export Markdown and DOCX → close with pending writes flushed.
- `DECISIONS.md` lists every deviation from this brief, each with a one-line reason.