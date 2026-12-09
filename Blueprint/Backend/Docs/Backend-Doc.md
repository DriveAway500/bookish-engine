# MosaicPlus Backend — Technical Documentation

Rust backend of the MosaicPlus desktop application (Tauri 2). It owns the project's files, keeps them
consistent between memory and disk, versions them with Git, and exports them to Markdown and Word. The
React/TypeScript frontend talks to it only through the typed bridge in `src/backend/`
(`commands.ts`, `events.ts`, `types.ts`, `errors.ts`, `invoke.ts`).

> **Source of truth for the wire format:** the TypeScript bridge. The Rust types are written to match it,
> and `tests/contract.rs` fails if they drift. Field names on the wire are **snake_case**.

> **About this document.** It is the single reference for the backend: product invariants, engineering
> conventions, module scopes and internals, reference, flows and quality gates. See
> [§3](#3-architecture), [§4](#4-design-principles-and-invariants), [§11](#11-testing-and-quality-gates) and
> [§12](#12-extending-the-backend).

## Table of contents

1. [Overview](#1-overview)
2. [Getting started](#2-getting-started)
3. [Architecture](#3-architecture)
4. [Design principles and invariants](#4-design-principles-and-invariants)
5. [Module reference](#5-module-reference)
   - [error](#51-error) · [paths](#52-paths) · [fs](#53-fs) · [canvas](#54-canvas) · [persist](#55-persist)
   - [store](#56-store) · [git](#57-git) · [export](#58-export) · [project](#59-project) · [ipc](#510-ipc) · [lib.rs](#511-librs)
6. [IPC reference](#6-ipc-reference)
7. [Key flows](#7-key-flows)
8. [On-disk formats](#8-on-disk-formats)
9. [Configuration and tunables](#9-configuration-and-tunables)
10. [Concurrency model](#10-concurrency-model)
11. [Testing and quality gates](#11-testing-and-quality-gates)
12. [Extending the backend](#12-extending-the-backend)
13. [Frontend usage examples](#13-frontend-usage-examples)
14. [Limitations and known gaps](#14-limitations-and-known-gaps)

---

## 1. Overview

MosaicPlus is a writing tool. A **project** is a normal folder on disk containing Markdown documents
(*pieces*), optional **canvases** (a folder whose pieces are laid out spatially and connected by labeled
arrows), and a Git repository. The backend provides:

| Capability | Summary |
|---|---|
| **In-memory source of truth** | Every `.md` file and the app's own files in `.mosaicplus/` are loaded at open. Reads never touch the disk. |
| **Safe persistence** | Edits are written behind the scenes: debounced, coalesced, ordered, atomic, and checked for external drift so nothing is ever silently overwritten. |
| **External change handling** | A file watcher plus periodic reconciliation merge outside edits; real collisions become explicit *conflicts* the author resolves. |
| **Canvas model** | Validated, versioned schema, deterministic JSON on disk, semantic diffs. Every folder — **including the project root** — can have a canvas. |
| **App data in one place** | Everything the app writes (canvases, book settings) lives in the hidden `.mosaicplus/` folder at the project root; the author's folders contain only the author's files. |
| **Git** | Init, status, commit, log, diff (with canvas-aware diffs), file history, blame, parallel checkout, restore with safety snapshot, clone, push, pull. |
| **Export and reading order** | Markdown or DOCX, ordered by connections, spatial position, name or the generated *reading flow* (complete source-to-sink routes covering every arrow; merges and splits repeat documents, cycles are cut and reported); table of contents and chapter numbering. |
| **Typed IPC** | 36 Tauri commands and 8 event channels with stable, machine-readable error codes. |

Scale and quality: ~13.5k lines of Rust (12.5k in `src/`, 1k in `tests/`), `#![forbid(unsafe_code)]`, no
`unwrap`/`expect`/`panic` in production code, 180 automated tests (166 unit, 4 architecture, 9 contract, 1 end-to-end).

---

## 2. Getting started

### 2.1 Requirements

* Rust ≥ 1.85 (edition 2021), tested with 1.89.
* Tauri 2 prerequisites for your OS (on Linux: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`,
  `libayatana-appindicator3-dev`, `librsvg2-dev`, `libsoup-3.0-dev`, `libssl-dev`, `pkg-config`).
* The domain code does **not** need Tauri/WebKit: build with `--no-default-features` to compile and test it
  on a headless machine.

### 2.2 Layout of the crate

```text
src-tauri/
├── Cargo.toml              # features: default = ["tauri-app"]
├── .cargo/config.toml      # resolver: prefer versions compatible with rust-version
├── build.rs                # runs tauri_build only when the tauri-app feature is on
├── tauri.conf.json         # reference config (strict CSP)
├── capabilities/default.json
├── src/
│   ├── main.rs             # calls mosaicplus_lib::run()
│   ├── lib.rs              # composition root: Tauri builder + graceful shutdown
│   └── modules/
│       ├── error/    paths/    fs/    canvas/    persist/
│       ├── store/    git/      export/    project/    ipc/
└── tests/
    ├── architecture.rs     # dependency graph and "no surprises" rules
    ├── contract.rs         # Rust ⇄ TypeScript bridge contract; reads src/backend/*.ts and src/lib/paths.ts directly
    └── e2e.rs              # complete author journey
```

### 2.3 Build, run, test

```bash
# Full application (needs Tauri system libraries)
cargo tauri dev            # or: cargo build

# Domain code only (no WebKit needed): all unit tests
cargo test --no-default-features --lib

# Everything, including the IPC layer and the contract tests
cargo test --lib --test architecture --test contract --test e2e

# Quality gates
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

### 2.4 Cargo features

| Feature | Default | Effect |
|---|---|---|
| `tauri-app` | yes | Enables `tauri`, `tauri-plugin-dialog`, `tauri-plugin-opener`, the `ipc` module, `run()` and the binary. Without it only the domain modules compile. |

The crate keeps Tauri's `staticlib`/`cdylib`/`rlib` crate types (mobile template). A debug build of the static
library is large; trim `crate-type` if you only target desktop.

### 2.5 Main dependencies

| Crate | Used for |
|---|---|
| `tauri`, `tauri-plugin-dialog`, `tauri-plugin-opener` | Desktop shell, folder picker, open/reveal files in the OS |
| `tokio`, `tokio-util` | Async runtime, channels, cancellation |
| `git2` | Git (libgit2) |
| `notify`, `notify-debouncer-full` | File watching |
| `ignore` | Directory scan honoring `.gitignore` |
| `dashmap`, `parking_lot` | Concurrent maps, locks |
| `blake3` | Content hashing |
| `tempfile` | Atomic writes |
| `trash` | Deleting to the OS trash |
| `pulldown-cmark`, `docx-rs` | Markdown parsing, DOCX generation |
| `serde`, `serde_json`, `thiserror`, `tracing` | Serialization, errors, logging |

---

## 3. Architecture

### 3.1 Layers and allowed dependencies

Modules form a strict, acyclic graph (enforced by `tests/architecture.rs`). Arrows mean "may import".

```mermaid
graph TD
    ipc --> project
    project --> store
    project --> git
    project --> export
    project --> persist
    export --> store
    store --> persist
    store --> canvas
    store --> fs
    persist --> fs
    git --> canvas
    canvas --> paths
    fs --> paths
    paths --> error
    fs --> error
    persist --> error
    store --> error
    git --> error
    export --> error
```

| Module | May import | Responsibility |
|---|---|---|
| `error` | — | `MosaicError`, error codes, serialization |
| `paths` | error | `ProjectPath` (validated relative path), `DirEntry`, `layout` (where the app keeps its files in `.mosaicplus/`) |
| `fs` | error, paths | The only module that touches the disk |
| `canvas` | error, paths | Pure canvas model: schema, validation, diff |
| `persist` | error, fs, paths | Write-behind worker |
| `store` | error, paths, fs, canvas, persist | In-memory project state and its state machine |
| `git` | error, paths, canvas | Git behind a trait |
| `export` | error, paths, fs, canvas, store | Markdown/DOCX export |
| `project` | all domain modules | Orchestration, background tasks, app state |
| `ipc` | all | Tauri commands, DTOs, event bridge |

Modules can be built and tested in dependency order: `error → paths → fs → canvas → persist → store → git →
export → project → ipc → lib.rs`. Each module's public API is intentionally narrow and re-exported from its
`mod.rs`.

Additional enforced rules:

* `tauri` appears only in `ipc` (and `lib.rs`).
* `std::fs` appears only in `fs`, with two documented exceptions: `git/git2_impl.rs` (the exclude file,
  empty-destination check, removing stale tracked files on restore) and `project/recent.rs` (reading its JSON).
* No `.unwrap()`, `.expect(`, `panic!(`, `todo!(`, `unimplemented!(` or `unsafe` in production code.

### 3.2 Runtime picture

```text
 React frontend ──invoke──▶ ipc::commands ──▶ App ──▶ Project ──▶ ProjectState (memory)
        ▲                                                │   │          │
        │ events                                         │   │          ├─▶ persist channel ─▶ PersistWorker ─▶ fs (atomic writes)
        └──────── ipc::events (bridge) ◀── broadcast ◀───┘   │          │
                                                             │          └◀─ callbacks (saved / error)
                                  fs watcher ─▶ fs_loop ─────┘
                                  reconcile / resync / status loops
                                  Git2Backend (blocking, via spawn_blocking)
```

* **`App`** holds at most one open **`Project`**.
* **`Project`** owns the `ProjectState`, the persistence worker, the watcher, the git backend and four
  background tasks.
* **`ProjectState`** is the single in-memory source of truth. Commands mutate it synchronously and enqueue
  persistence; they never wait for the disk.

### 3.3 Module scopes

What each module owns, and what it deliberately refuses to know. Keeping the refusals is what keeps the graph acyclic.

| Module | Owns | Deliberately does not |
|---|---|---|
| `error` | The closed `MosaicError` set, stable codes, `{ code, message, details }` serialization | Perform I/O, know any other module, write UI prose beyond a short canonical message |
| `paths` | Validated root-relative paths (`ProjectPath`), `DirEntry`, the `.mosaicplus/` layout | Touch the disk, know Git, the store or persistence |
| `fs` | **All** disk access: atomic writes, bounded reads with encoding detection, hashing, tree scan, trash, watcher | Know what a project, canvas, dirty file or Git is; decide whether an event is the app's own echo; keep content in memory; decide conflicts (it only computes hashes) |
| `canvas` | Canvas model, validation, deterministic JSON, semantic diff | Any I/O; know the store, Git or the disk |
| `persist` | Write-behind worker: debounce, coalescing, ordering, drift check, retries, flush | Know what a canvas is or what Git is; decide *what* to write (the store does) |
| `store` | In-memory source of truth, file state machine, counters, events, reconcile, canvases | Write to the disk itself (it enqueues commands), run Git, scan more than the reconcile asks |
| `git` | Git behind the `GitBackend` trait, status cache, canvas-aware diff | See the store, the watcher or the persistence queue |
| `export` | Choosing and ordering documents, Markdown/DOCX rendering | Modify the project (it only writes the requested output file) |
| `project` | Lifecycle, composite operations, background tasks, recent projects | Know Tauri; hold domain rules of its own |
| `ipc` | Tauri commands, DTOs, event bridge, application state | Contain business logic |
| `lib.rs` | Composition root: builder, state, handler registration, graceful shutdown | Contain any behavior |

### 3.4 Module internals

| Module | Files | Main crates |
|---|---|---|
| `error` | `types.rs` (`MosaicError`, `ConflictKind`), `serialize.rs` | `thiserror`, `serde`, `serde_json` |
| `paths` | `project_path.rs` (`ProjectPath`), `dir_entry.rs`, `layout.rs` (`.mosaicplus/` mapping) | `serde` |
| `fs` | `atomic.rs` (atomic write, rename, trash, symlink guard), `read.rs` (bounded read, encoding, hash), `tree.rs` (scan), `watch.rs` (debounced watcher) | `notify`, `notify-debouncer-full`, `blake3`, `tempfile`, `ignore`, `trash` |
| `canvas` | `schema.rs` (model + deterministic JSON + schema version), `validate.rs`, `diff.rs` | `serde`, `serde_json` |
| `persist` | `command.rs` (`PersistCommand`, errors, callback), `io.rs` (`FileIo` trait), `worker.rs` | `tokio`, `tokio-util` |
| `store` | `state.rs` (state and queries), `files.rs` (mutations and canvases), `sync.rs` (watcher events, reconcile, persist callbacks), `conflict.rs` (`decide`), `events.rs` (`DomainEvent`) | `dashmap`, `parking_lot`, `tokio` |
| `git` | `backend.rs` (trait and DTOs), `git2_impl.rs`, `diff.rs` (text and canvas diff), `status_cache.rs` | `git2` |
| `export` | `order.rs` (document selection and ordering), `markdown.rs`, `docx.rs` | `pulldown-cmark`, `docx-rs` |
| `project` | `mod.rs` (`Project`), `tasks.rs` (background loops), `app.rs` (`App`), `recent.rs` | `tokio` |
| `ipc` | `mod.rs` (state, registration), `dto.rs`, `events.rs`, `commands/{project,files,canvas,git,export}.rs` | `tauri` |

Orchestration modules (`project`, `export`) add no external crates beyond those above.

---

## 4. Design principles and invariants

1. **Memory is the source of truth while the project is open.** Reads (`file_read`, `file_list`,
   `project_tree`, `canvas_load`) never touch the disk.
2. **No lost writes.** Every accepted edit is eventually written, or reported through `SaveFailed`/`Conflict`.
   `commit`, `restore`, `pull`, `checkout_parallel`, project switch and shutdown flush first.
3. **No silent overwrites.** Before replacing a file the worker compares the disk hash with the last hash
   it knows. A mismatch becomes a conflict; the external version stays on disk until the author decides.
4. **Atomic writes.** Temp file in the destination folder → `fsync` → permissions copied → rename → parent
   `fsync` (Unix). Readers never see a half-written file.
5. **Deletes are recoverable.** Deleting sends the path to the OS trash; there is no permanent-delete
   fallback. If the trash fails, the file stays and an `operation_failed` error is reported.
6. **Order is preserved.** Writes, renames, deletes and directory creations for a project are applied in the
   order issued; structural operations act as barriers for pending writes.
7. **Deterministic files.** Canvas JSON is serialized with sorted keys, pretty-printed, LF line endings and a
   trailing newline, so Git diffs are minimal and stable.
8. **Never touch what the author did not ask for.** The backend never edits canvas metadata on its own, never
   creates or modifies `.gitignore`, and never moves HEAD during `restore`.
9. **Containment.** Paths are validated lexically (`ProjectPath`) and the worker additionally resolves
   symlinks before writing, so nothing can escape the project root.
10. **Closed error set with stable codes.** The frontend branches on `code`, never on message text.
11. **No panics in production code.** Failures are values.
12. **The author's folders stay clean.** Everything the app writes (canvases, book settings) lives under
    `.mosaicplus/`. The folder is invisible in the author's tree (`project_tree`, `file_list`) and cannot be
    created into, renamed or deleted through the file commands.

### 4.1 Product invariants

These come from the product definition and constrain every module.

| | Invariant | How the backend honors it |
|---|---|---|
| P1 | **Files are the source of truth.** No database. | The only data outside the project is the recent-projects list in the OS config dir. |
| P2 | **The app never creates structure on its own.** | It writes canvas data only when the author creates or edits a canvas; it never renames, never infers chapters, never adds pieces by itself. |
| P3 | **Never auto-commit.** | Canvas drags are autosaved to disk but touch Git only when the author commits. |
| P4 | **Never lose the author's work.** | Atomic writes; drift check before overwriting; deletes go to the OS trash; `restore` snapshots first; files that are not valid UTF-8 are never written back. |
| P5 | **Real Git, standard format.** | No custom sync, no custom history. |
| P6 | **Human-readable, diff-friendly files.** | Pretty-printed JSON, sorted keys, trailing newline, LF endings. |
| P7 | **Portable projects.** | Persisted paths always use `/`; names invalid on Windows are rejected on every OS, so a repository cloned elsewhere opens. |
| P8 | **Offline-first.** | The network is touched only by explicit clone / push / pull. |

### 4.2 Engineering conventions

* **No panics** (`unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, unchecked indexing) and no `unsafe` in
  production code; enforced by `tests/architecture.rs` and `#![forbid(unsafe_code)]`.
* **Documentation and tests:** every public item has a `///` comment; every module has unit tests; behavior that
  crosses modules is tested in `tests/` or in the `project` integration tests.
* **Derives:** public data types derive `Debug` and `Clone` (and `PartialEq` when their fields allow), plus
  `Serialize` (and `Deserialize` when they are inputs).
* **Wire naming:** snake_case on IPC; camelCase inside the canvas file (see [§8](#8-on-disk-formats)). Timestamps
  cross IPC as `u64` milliseconds (`modified_ms`); Git commit times are Unix seconds; hashes are hex strings;
  `ProjectPath` is a `/`-joined string. The TypeScript bridge is hand-written and checked against Rust by the
  contract tests (no generated bindings).
* **Blocking policy:** all `fs`, `git2` and hashing work is blocking. Sync modules stay sync; async callers
  (`persist`, `project`, `ipc`) run it through `tokio::task::spawn_blocking`.
* **Locking policy:** never hold a `DashMap` guard or lock while sending on a channel, emitting an event or calling
  another module — copy what you need, drop the guard, then act. `parking_lot` locks (no poisoning). `broadcast`
  send errors (no receivers) are ignored.
* **Logging:** `tracing` macros are allowed everywhere; only the binary installs a subscriber.
* **Quality gate** before a change is considered done: see [§11](#11-testing-and-quality-gates).

---

## 5. Module reference

### 5.1 `error`

`MosaicError` is the only error type crossing module boundaries (`MosaicResult<T>` alias). It is `Clone`,
`Send + Sync + 'static`.

| Variant | Code | `details` payload |
|---|---|---|
| `Io { path, message, kind }` | `IO` | `{ path, kind }` (`kind` = `std::io::ErrorKind` name) |
| `InvalidPath { reason }` | `INVALID_PATH` | `null` |
| `InvalidMetadata { folder, reason }` | `INVALID_METADATA` | `{ folder }` |
| `NotFound { path }` | `NOT_FOUND` | `{ path }` |
| `AlreadyExists { path }` | `ALREADY_EXISTS` | `{ path }` |
| `Unsupported { reason }` | `UNSUPPORTED` | `null` |
| `Git { operation, message }` | `GIT` | `{ operation }` |
| `Conflict { path, kind }` | `CONFLICT` | `{ path, kind }` |
| `NotAProject { path }` | `NOT_A_PROJECT` | `{ path }` |
| `NoProjectOpen` | `NO_PROJECT_OPEN` | `null` |
| `AuthRequired { remote }` | `AUTH_REQUIRED` | `{ remote }` |
| `Export { reason }` | `EXPORT` | `null` |
| `Internal { message }` | `INTERNAL` | `null` |

Serialized form (what the frontend receives as the rejected value of `invoke`):

```json
{ "code": "CONFLICT", "message": "conflict at \"a.md\": DirtyVsExternal",
  "details": { "path": "a.md", "kind": "DirtyVsExternal" } }
```

* Paths inside `details` always use `/` as separator.
* `ConflictKind` is `"DirtyVsExternal"` (buffer has unsaved edits and the file changed on disk) or
  `"DeletedExternally"` (buffer has unsaved edits and the file was deleted).
* Helpers: `code()`, `io_from(path, err)`, `git(op, msg)`, `internal(msg)`, `not_found(path)`.
* On the frontend `normalizeBackendError` turns this payload into `MosaicBackendError` (`code`, `details`).

### 5.2 `paths`

**`ProjectPath`** is a normalized, validated path relative to the project root. Its internal form is always
`/`-joined, so behavior is identical on Windows, macOS and Linux. It serializes as a plain string and works as
a JSON map key.

Construction (`ProjectPath::new`) normalizes `\` to `/`, drops empty and `.` components, and **rejects**:

| Rule | Examples |
|---|---|
| Empty path | `""`, `"."` |
| Absolute paths / drive letters | `/etc/x`, `C:\x` |
| `..` anywhere | `a/../b` |
| `.git` component (case-insensitive) | `a/.GIT/config` |
| Windows reserved names (stem before the first dot) | `CON`, `nul.txt`, `COM1` |
| Characters `< > : " \| ? *` and control characters | `a:b`, `a\nb` |
| Component ending in `.` or space | `dir./x`, `x ` |
| Component > 255 bytes, total > 1024 bytes | — |
| Non-UTF-8 | — |

The project root is a separate value (`ProjectPath::root()`, the empty path; its wire form is `""`). It is
accepted where a *folder* is expected — `file_list`, every `canvas_*` command and the `folder` of an export source —
and rejected by every other command.

Useful operations: `resolve(root)` (absolute path), `join`, `strip_prefix`, `parent_folder`, `file_name`,
`extension`, `starts_with` (component-wise: `ab/c` does **not** start with `a`).

**`paths::layout`** is the single place that knows where the app keeps its own files (the frontend mirrors it in
`src/lib/paths.ts`, and a contract test fails if the two drift):

| Function | Result |
|---|---|
| `book_file()` | `.mosaicplus/book.json` |
| `canvas_dir(folder)` | `.mosaicplus/canvases/<folder>` (the root maps to `.mosaicplus/canvases`) |
| `canvas_file(folder)` | `.mosaicplus/canvases/<folder>/.canvas.json` (the root: `.mosaicplus/canvases/.canvas.json`) |
| `canvas_folder(path)` | Inverse of `canvas_file`; `None` for any other path |
| `is_app_path(path)` / `is_app_data(path)` | Inside `.mosaicplus/` / a file the app reads and writes itself (book settings or a canvas) |

**Hidden folders** (any component starting with `.`) have no canvas (`canvas_file` fails with `INVALID_PATH`). That
rule is also what makes the layout collision-free: a mirror folder is always named like a visible project folder,
while the canvas file next to it starts with a dot. `.mosaicplus` itself is a valid path; it is *reserved* by the
store (see [§5.6](#56-store)).

**`DirEntry`** `{ path, kind: File | Dir, size, modified }`; on the wire `DirEntryDto`
`{ path, kind: "File" | "Dir", size, modified_ms }`.

### 5.3 `fs`

Blocking API and the only module that talks to the disk. Async callers use `spawn_blocking`.

| Function | Behavior |
|---|---|
| `write_atomic(path, bytes)` | Creates missing parents; temp file named `.mosaic-tmp-*` in the destination folder; write, flush, `fsync`; copies the existing file's permissions; renames over the target; `fsync`s the parent (Unix). |
| `hash_bytes`, `hash_file` | BLAKE3. `hash_file` streams with a 64 KiB buffer. `Blake3Hash` is displayed/serialized as 64 lowercase hex chars. |
| `read_with_limit(path, max)` | Reads and classifies: `Utf8`, `LossyUtf8` (invalid UTF-8, decoded lossily), `Binary` (NUL in the first 8 KiB or > 5 % control bytes; `content` empty). The hash is always over the **raw bytes**; BOM and CRLF are preserved. Over the limit → `UNSUPPORTED`. |
| `scan_tree(root, opts)` | Recursive listing, root excluded, sorted by path. Skips `.git/`, temp files and names that are not valid `ProjectPath`s; **never follows symlinks** (they are not listed). With `respect_gitignore` it honors `.gitignore` even without a repository. Empty folders are included. |
| `rename_path(from, to)` | Refuses to overwrite (`ALREADY_EXISTS`); creates the parent of `to`. |
| `remove_path(path)` | Sends to the OS trash; missing path is success; never permanent deletion. |
| `ensure_within_root(root, target)` | Canonicalizes the root and the deepest existing ancestor of `target`; fails with `INVALID_PATH` if it escapes (symlink defense). |
| `probe`, `file_meta`, `canonicalize`, `dir_is_empty`, `create_dir` | Small typed wrappers used by the other modules. |
| `WatcherHandle::start(root, tx)` | Debounced recursive watcher (400 ms). See below. |

`scan_tree` **does** list `.mosaicplus/` (the store needs those files); hiding it from the author is the store's job.

**Watcher.** Emits `FsEvent` with absolute paths: `Modified`, `Created`, `Removed`, `Renamed { from, to }`,
`Bulk`. Events for `.git`, `.mosaic-tmp-*` files and paths outside the root are dropped. More than 64 events in
one batch, a watcher error, or a full channel collapse into a single `Bulk` ("please reconcile"). Dropping the
handle stops the watcher. The callback runs on a foreign thread and uses `try_send`, so it can never block.

### 5.4 `canvas`

Pure model — no I/O.

```rust
CanvasMeta { folder, schema_version, pieces: BTreeMap<ProjectPath, PieceLayout>,
             connections: Vec<Connection>, view_state: ViewState }
PieceLayout { x, y, w, h, collapsed }
Connection  { id, from, to, label }
ViewState   { pan_x, pan_y, zoom }
```

All paths in memory and on the wire are **root-relative**; on disk they are **relative to the canvas folder**
(so renaming the folder never invalidates the file). `folder` is the empty string for the project root, whose
canvas works exactly like any other folder's (pieces are the root's direct children).

**Validation** (`CanvasMeta::validate`, also run on load and before every save):

* all numbers finite; piece `w`, `h` > 0; `zoom` > 0;
* connection ids unique and < 2^53 (JavaScript-safe);
* every connection endpoint is a key of `pieces`;
* labels ≤ 500 characters (empty labels are allowed).

Failure → `INVALID_METADATA { folder }`.

**Serialization.** `to_json` produces sorted keys at every level, pretty printing, LF endings, a trailing
newline; connections are ordered by `id`. Deterministic: the same canvas always yields the same bytes.
`from_json(bytes, folder)` parses and validates. Piece paths outside the canvas folder make `to_json` fail.

**Schema version.** Only `schemaVersion` 1 is read. A missing or different version is rejected with
`INVALID_METADATA`; there is no migration code while the application is in its test phase (see
[§12](#12-extending-the-backend) for how to add one).

**Dangling pieces** (`dangling(exists)`): pieces whose file no longer exists. Loading tolerates them;
**saving** rejects them (see `canvas_save`).

**Semantic diff** (`diff_canvases(a, b)` → `CanvasDiff`): `added_pieces`, `removed_pieces`, `moved`
(`{ path, from: [x, y], to: [x, y] }`), `connections_added`, `connections_removed`. Connections are compared by
`(from, to, label)` — changing only the id is not a difference. Size, collapsed state and viewport are ignored.

### 5.5 `persist`

The write-behind worker: one Tokio task per open project that owns the receiving end of the persistence
channel.

**Commands** (`PersistCommand`)

| Command | Semantics |
|---|---|
| `Write { path, snapshot, content_hash, expected_disk_hash }` | Coalesced per path: a newer write replaces the payload but keeps the **oldest** `expected_disk_hash`. Flushed after a quiet period (`debounce`) or `max_wait`, whichever comes first. |
| `CreateDir { path }` | Barrier: pending writes are flushed first. |
| `Rename { from, to }` | Barrier. Refuses to overwrite. Re-keys the worker's own "last written" hashes. |
| `Delete { path }` | Drops pending writes under that path **before** the barrier, then moves to trash. |
| `Flush { ack }` | Drains everything queued before it, then answers with the first error since the previous flush (or `Ok`). |

**Executing a write** (in order):

1. `ensure_within_root` (symlink defense).
2. If `verify_on_write` and the file exists, hash the disk. The expected hash is the worker's own last write
   for that path, else the command's `expected_disk_hash`.
   * disk hash == content being written → nothing to do, reported as saved;
   * disk hash == expected → proceed;
   * otherwise → **drift**: the file is left untouched, `DriftDetected` is reported, `flush` returns
     `CONFLICT`. A file that exists when `None` was expected is also drift.
3. `write_atomic`, retried up to `max_retries` times with a 50 ms backoff → `WriteFailed` on exhaustion.
4. On success the hash is remembered (so consecutive writes never produce a false drift) and
   `PersistCallback::on_saved(path, hash)` fires.

**Errors** (`PersistErrorKind`, serialized `snake_case`): `write_failed`, `drift_detected`, `operation_failed`
(rename/delete/create-dir), `cancelled` (worker dropped with writes pending).

**Lifecycle.** `PersistWorker::flush()` is async; `shutdown()` performs a final flush and waits for the task.
Dropping the worker without `shutdown` aborts without writing and reports `cancelled` for every pending path.
If every command sender is dropped the worker flushes what it has and keeps serving control requests.

**Options** (`PersistOptions`): `verify_on_write = true`, `max_retries = 2`, `debounce = 500 ms`,
`max_wait = 3 s`.

Disk access goes through an internal `FileIo` trait, so tests inject failures without touching the real disk.

### 5.6 `store`

`ProjectState` is the in-memory source of truth for one open project. Its methods are synchronous and never
wait on the disk (the three that do disk I/O — `on_fs_event`, `reconcile`, `resolve_conflict` — are called
through `spawn_blocking`).

#### What it holds

| Data | Type | Notes |
|---|---|---|
| Files | `DashMap<ProjectPath, FileEntry>` | Loaded `*.md` files and the app's files under `.mosaicplus/` |
| Canvases | `DashMap<folder, CanvasMeta>` | Parsed cache, kept in sync with the canvas file; the root is key `""` |
| Tree | `RwLock<BTreeMap<ProjectPath, DirEntry>>` | **Every** file and folder, loaded or not. The public `tree()` / `list_dir()` hide `.mosaicplus/` |
| Queues | persistence `mpsc::Sender`, `broadcast::Sender<DomainEvent>`, ordered `deferred` queue | |
| Counters | `dirty`, `in_flight`, `uncommitted` (atomics) | |

What is loaded: the author's `*.md` files and the **app files** (`is_loadable_path`: `.mosaicplus/book.json` and the
canvas files under `.mosaicplus/canvases/`), up to **5 MiB** (`MAX_LOAD_BYTES`). Any other file under
`.mosaicplus/` is ignored. Larger files, binary files and non-UTF-8 files are listed in the tree and loaded
**read-only** (empty content for binary/too large, lossy content for invalid UTF-8). Other files (images,
`.txt`, …) appear only in the tree.

Each `FileEntry` stores: content (`Arc<String>`), content hash, `on_disk_hash` (`None` = never saved), size,
mtime, `state`, `in_flight`, `needs_enqueue`, `retry_at`, and a mode (`Editable` / `ReadOnly(reason)`).

#### State machine

```mermaid
stateDiagram-v2
    [*] --> Clean: populate / loaded from disk
    Clean --> Dirty: write_file / create_file
    Dirty --> Dirty: write_file (coalesced)
    Dirty --> Clean: write completed with latest hash\nor disk equals memory
    Dirty --> Conflicted: disk changed or deleted\n(fs event, reconcile, drift on write)
    Conflicted --> Dirty: resolve KeepMine
    Conflicted --> Clean: resolve TakeTheirs\nor disk equals memory
    Clean --> Clean: external change → reload
    Clean --> [*]: external delete → entry dropped
```

* A **Conflicted** entry still accepts edits in memory but nothing is enqueued until the author resolves it.
* `DirtySummary.pending_writes` counts entries whose state is not `Clean` (Dirty **and** Conflicted).
  `in_flight` counts entries with a write currently queued in the worker.
* Counters are updated by one function (`account(before, after)`) on every state transition, so they cannot
  drift. `DirtyChanged` is emitted only when the dirty count actually changes.

#### Decision table (`decide`)

Pure function over `(state, memory_hash, old_disk_hash, new_disk)`; used by watcher events and by `reconcile`.

| New disk state | Condition | Decision |
|---|---|---|
| Hash == `old_disk_hash` | — | `NoOp` (our own write, or a touch) |
| Hash == memory hash | any state | `AdoptClean` (record the hash, mark Clean) |
| Other hash | Clean | `Reload` (replace content, emit `external_change: Modified`) |
| Other hash | Dirty | `ConflictModified` (keep memory, emit `conflict: DirtyVsExternal`) |
| Other hash | Conflicted | `NoOp` (already reported once) |
| Missing | never saved (`old_disk_hash == None`) | `NoOp` (the write simply has not happened yet) |
| Missing | Clean | `Remove` (drop entry, `external_change: Removed`, `tree_changed`) |
| Missing | Dirty | `ConflictDeleted` (`conflict: DeletedExternally`) |
| Missing | Conflicted | `NoOp` |

Entries with `in_flight == true` are ignored by external-change handling (the worker's drift check covers
them).

#### Public API

**Reads (memory only):** `read_file`, `file_snapshot` (content plus `dirty`, `conflicted`, `read_only`,
`on_disk_hash`), `list_dir`, `tree`, `is_dir` (the root counts), `get_canvas`, `load_canvas`, `contains`,
`conflicted_paths`, `dirty_summary`.

**The app folder.** `.mosaicplus/` is managed by the app: `create_dir`, `delete` and `rename` (as source or
destination) reject any path inside it with `INVALID_PATH`. Its files are still readable and writable by path — the
frontend keeps the book settings in `.mosaicplus/book.json` that way. An app file that does not exist yet follows the
normal rule (`write_file` → `NOT_FOUND`, then `create_file` and `write_file`), except that `create_file` does not
need the parent folders to exist: they are recorded in memory and the persistence worker creates them on disk
together with the file.

**Mutations**

| Method | Behavior and errors |
|---|---|
| `write_file(path, content)` | Replaces content, marks Dirty, enqueues a write. Identical content is a no-op. `NOT_FOUND` if unknown; `UNSUPPORTED` if read-only or in the tree but not loaded. Writing a canvas file refreshes the canvas cache. |
| `create_file(path)` | Entry starts Dirty with `on_disk_hash = None`; an empty file is queued. `ALREADY_EXISTS`; `NOT_FOUND` if the parent folder is missing (app files excepted, see above). |
| `create_dir(path)` | Adds the folder to the tree and queues `CreateDir`. Same errors; `INVALID_PATH` inside `.mosaicplus/`. |
| `delete(path)` | Removes files, canvases and tree nodes of the whole subtree from memory immediately, fixes counters, queues `Delete` (trash). **When the path is a folder, its mirror under `.mosaicplus/canvases/` (the folder's canvas and those of its sub-folders) is deleted too.** `NOT_FOUND` if unknown. |
| `rename(from, to)` | Moves files, tree nodes and cached canvases (rewriting root-relative piece paths). **When a folder is renamed, its canvas mirror is renamed in the same operation** (`Rename(from→to)` then `Rename(.mosaicplus/canvases/from → …/to)`), so nested canvases follow. Stale canvas data already sitting at the destination is dropped first; if the new name is hidden the canvases are dropped. Dirty entries are re-queued under their new names. Errors: `NOT_FOUND`, `ALREADY_EXISTS`, `INVALID_PATH` (moving a folder into itself, root, app folder). Renaming a *piece* does **not** edit the canvas that references it. |
| `save_canvas(folder, meta)` | `folder` may be the root. Forces `meta.folder`, validates, rejects dangling pieces (`INVALID_METADATA` listing the missing paths), serializes deterministically, updates the cache and writes the canvas file (created if missing). Unchanged JSON queues nothing. `NOT_FOUND` if the folder is not a known directory; `INVALID_PATH` for hidden folders. **Never touches Git.** |
| `create_canvas(folder)` | `folder` may be the root. Creates the folder if needed and an empty canvas. `ALREADY_EXISTS` if the canvas file exists. |
| `resolve_conflict(path, KeepMine \| TakeTheirs)` | `KeepMine`: re-reads the disk hash, goes back to Dirty and queues the write. `TakeTheirs`: reloads from disk (or drops the entry if the file is gone). Resolving a non-conflicted file is a no-op. |

**Synchronization:** `on_fs_event(FsEvent)`, `reconcile()`, `invalidate_disk_stamps()`.

* `on_fs_event` handles single-file events through `decide`. Directory events, renames and unknown
  directories are routed to a full `reconcile`. Paths in `.git`, temp files and paths outside the root are
  ignored. New files are loaded if loadable and announced with `external_change: Created` + `tree_changed`.
* `reconcile()` scans the disk and applies `decide` to every loaded file, hashing only those whose size or
  mtime differ from what was recorded; adds files that appeared; rebuilds the tree from the scan **keeping**
  files and folders that exist only in memory and have not been written yet. Returns
  `ReconcileReport { scanned, drift_resolved, conflicts }` where `conflicts` is the number of files currently
  in conflict.
* `invalidate_disk_stamps()` forgets recorded mtimes so the next `reconcile` re-hashes everything (used after
  bulk disk changes such as restore and pull).

**Persistence callbacks:** `on_persist_completed(path, hash)`, `on_persist_error(error)`,
`resync_persist_queue()`.

| Persist outcome | Effect on the entry |
|---|---|
| Completed with the latest hash | Clean, `in_flight` cleared, `file_saved` + `dirty_changed` |
| Completed with an older hash (newer edits exist) | Stays Dirty, `on_disk_hash` updated, `file_saved` still emitted |
| `drift_detected` | Dirty → Conflicted, `save_failed` + `conflict: DirtyVsExternal` |
| `write_failed` | `in_flight` cleared, retried by `resync_persist_queue` after 5 s |
| `cancelled` | `in_flight` cleared, re-queued by the next resync |
| `operation_failed` | `save_failed` event only |

**Back-pressure.** Enqueueing uses `try_send` and never blocks. If the channel is full:

* a write marks the entry `needs_enqueue`;
* a rename/delete/create-dir goes to an **ordered `deferred` queue**; while it is non-empty, later writes are
  also held back (`needs_enqueue`) so they cannot overtake a pending rename.

A one-second background loop calls `resync_persist_queue()`, which first drains `deferred` in order and then
re-sends entries that need it.

#### Events (`DomainEvent`)

| Variant | Wire `type` | Fields |
|---|---|---|
| `FileSaved` | `file_saved` | `path` |
| `SaveFailed` | `save_failed` | `path` (nullable), `kind`, `message` |
| `ExternalChange` | `external_change` | `path`, `kind: "Modified" \| "Created" \| "Removed"` |
| `Conflict` | `conflict` | `path`, `kind: "DirtyVsExternal" \| "DeletedExternally"` |
| `DirtyChanged` | `dirty_changed` | `count` |
| `UncommittedChanged` | `uncommitted_changed` | `count` |
| `TreeChanged` | `tree_changed` | — |

Events are collected while holding map guards and emitted **after** the guards are dropped.

### 5.7 `git`

Git sits behind the `GitBackend` trait (blocking). The default implementation, `Git2Backend`, stores only the
repository root and opens the repository per operation (`git2::Repository` is not `Sync`). Git operates on the
working tree **on disk** and never sees the store — that is why the project layer flushes before calling it.

#### `GitBackend`

| Method | Behavior |
|---|---|
| `open_or_init(root)` | Opens the repository at `root` (never searches parent folders) or initializes it with branch `main`. Ensures `.git/info/exclude` contains `.mosaic-tmp-*` (once). Does **not** create `.gitignore`. |
| `status()` | `GitStatus { branch, upstream, ahead, behind, modified, added, deleted, untracked }`; each path appears in exactly one list (priority: deleted > added > untracked > modified); `total()` feeds the "not yet versioned" counter. Works on an unborn branch. **`ahead`/`behind`/`upstream`** are computed locally from the remote-tracking ref (configured upstream, else `origin`, else the first remote): no remote → `0`/`0`/`null`; remote configured but branch never pushed → `ahead` = all local commits, `upstream = null`; otherwise real counts with `upstream` like `"origin/main"`. `behind` is as of the last fetch/pull. |
| `commit(message, author)` | Rejects an empty message. Stages everything (respecting `.gitignore`, including deletions). Idempotent: if the resulting tree equals the parent's, returns the existing commit instead of creating an empty one. Errors with "nothing to commit" on an empty first commit. |
| `log(limit, offset)` | Newest first (time-sorted). Empty on an unborn branch. `CommitInfo { id, short_id (7 chars), message, author, timestamp (seconds), parents }` — `parents` is empty for the root commit and has two entries for a merge. |
| `diff(from, to)` | Tree-to-tree with rename detection. Binary files report `"Binary files differ"`. For canvas metadata files, `FileDiff.canvas` carries the **semantic** diff; if either side fails to parse it is `None` and the textual diff is still returned — diffing never fails because of a broken canvas. |
| `file_at(commit, path)` | Content of `path` as stored in `commit`, read from the object database (no checkout, nothing touched on disk). `NOT_FOUND` if the file did not exist in that commit, `UNSUPPORTED` if it is binary (contains NUL), invalid commit id → `GIT`. |
| `file_history(path)` | Commits where the file's content id differs from the first parent's (including the commit that created it). Does not follow renames. |
| `blame(path, range?)` | Line authorship at HEAD; 1-based inclusive range, clamped to the file. `NOT_FOUND` if the file is not in HEAD. |
| `checkout_parallel(commit, dest)` | Exports the commit's tree into `dest` without touching the main repository's HEAD, index or working tree and without creating a worktree. `dest` must be missing or empty (`ALREADY_EXISTS`). The exported folder has no `.git`. |
| `restore(commit)` | See below. |
| `clone_repo(url, dest, auth)` | Clones and ensures the exclude rule. Works without an open project. |
| `remote_config()` | Lists remotes with sanitized display URLs and reports explicit/effective MosaicPlus defaults. |
| `add_remote(name, url)` / `set_remote_url(name, url)` | Validates and changes repository-local remote configuration. Embedded credentials are rejected. |
| `remove_remote(name)` / `set_default_remote(name)` | Removes a remote and clears a matching default, or selects an existing remote as the MosaicPlus default. |
| `push(auth)` | Resolves the effective remote in the backend and pushes the current branch. Reports `PushReport { updated, commits_pushed }`. |
| `pull(auth)` | Resolves the effective transport remote in the backend. See below. |

**Repository remotes and default resolution**

Remote definitions remain in the repository's `.git/config`. The explicit MosaicPlus default is stored at
`mosaicplus.defaultRemote` in the local config level only; global Git config is never changed. Resolution uses a
valid explicit value first, falls back to `origin` only when no explicit value exists, and reports an error for a
dangling explicit value. With neither an explicit value nor `origin`, synchronization is blocked. Removing the
selected remote clears the explicit key, allowing the `origin` fallback if present.

Changing the MosaicPlus default does not edit `branch.<name>.remote` or `branch.<name>.merge`. Push sends the current
branch to the same branch name on the selected remote. Pull uses the selected remote for transport, but integrates
the current branch's configured `branch.<name>.merge` target when present; `branch.<name>.remote` does not override
the selected transport. If no merge target is configured, the current local branch name is the deterministic target.
The fetched ref is stored under `refs/remotes/<selected-remote>/<merge-target>`. Git status continues to derive its
upstream independently from branch tracking configuration.

Remote URLs returned to the frontend are sanitized: user-info, sensitive query values, and fragments are not
exposed, and a flag indicates that a URL was sanitized. Existing repository configuration is not rewritten merely
by reading settings. New URLs containing passwords in scheme user-info, sensitive query parameters, or non-empty
fragments are rejected. Username-only SSH URLs (including `ssh://git@host/path`) and SCP-style SSH URLs remain
supported, with their usernames redacted for display. Transport errors use generic remote-specific messages so
libgit2 cannot echo an unsanitized URL.

**`restore(commit)`**

1. Takes a **safety snapshot**: stages the whole working tree (tracked and untracked) into a temporary tree,
   creates a commit object **without moving any ref**, and stores it as
   `refs/mosaic/pre-restore/<unix-ts>` (a numeric suffix avoids overwriting earlier snapshots). The on-disk
   index is not modified.
2. Forces the working tree and index to the target commit's tree. Tracked files that do not exist in the
   target are removed; untracked files are left alone.
3. **HEAD and the branch do not move** and no commit is created; the author reviews and commits (or not).

To recover from a restore: `git checkout refs/mosaic/pre-restore/<ts> -- .` (or inspect the snapshot).

**`pull(auth)`**

1. Refuses with a `GIT` error if the working tree has any change (`status().total() > 0`).
2. Resolves the MosaicPlus default remote for transport. The merge target is `branch.<current>.merge` when set;
  otherwise the current branch name is used. A configured `branch.<current>.remote` does not change the transport.
3. Fetches `+refs/heads/<merge-target>:refs/remotes/<selected-remote>/<merge-target>`. A remote without that branch → "not updated".
4. Up to date → `updated: false`. Fast-forward (and unborn local branch) → moves the branch and checks out.
5. Diverged → merge. **If the merge has conflicts it is aborted**: the repository is returned to a clean state
   (no merge-in-progress, working tree reset to HEAD) and the conflicting paths are returned in
   `PullReport.conflicts`. Otherwise a merge commit is created (`Merge branch '<b>' of <remote>`).
6. The project layer then reconciles memory with the new disk state and merges any in-memory conflicts into the
   report.

#### Authentication

```rust
enum GitAuth { SshAgent, SshKey { key_path }, Token { token }, None }
trait CredentialsProvider { fn load(&self, remote: &str) -> MosaicResult<GitAuth>; }
```

* If the caller passes `GitAuth::None` and the backend was built with `Git2Backend::with_credentials(provider)`,
  the provider is called **once per remote operation** (an explicit auth never calls it).
* The credentials callback gives up after 2 attempts, so a wrong password cannot loop forever.
* Authentication-looking failures (`ErrorCode::Auth`, 401/403, "authentication"…) map to `AUTH_REQUIRED
  { remote }`.
* `GitAuth`'s `Debug` output redacts tokens. It is not `Serialize`.
* `new_app_state` currently builds `Git2Backend::new()` without a provider — see [§14](#14-limitations-and-known-gaps).

#### `StatusCache`

`Mutex<Option<GitStatus>>` with `get`, `invalidate`, `refresh(&dyn GitBackend)`. It has no timer of its own;
`project` decides when to refresh.

### 5.8 `export`

`export(state, options)` renders the selected pieces **from memory** (unsaved edits are included) and writes the
output file atomically.

```rust
ExportOptions { source, format: Markdown | Docx, ordering, include_toc, number_chapters, output }
ExportSource  = Folder(canvas folder, root allowed) | ExplicitOrder(Vec<ProjectPath>)
ExportOrdering = Connections (default) | Spatial | Alphabetical | ReadingFlow
```

**Validation.** `output` must be an absolute path with no `.git` component. If no document remains after
resolving the source, the export fails with `EXPORT` ("there are no documents to export").

**Choosing and ordering documents** (`resolve_order`, and `resolve_reading_flow` for the Book domain)

* `ExplicitOrder`: exactly the given order; missing ones are skipped with `MissingDocument`.
* `Folder`: the folder must exist (`NOT_FOUND` otherwise; the project root always does). A saved canvas is
  optional: without one, pieces get a default grid layout and no connections. `INVALID_METADATA` propagates.
  Hidden entries (so `.mosaicplus/`) are never pieces.
  * **Nodes.** Markdown files are nodes (weight 1). Sub-folders are nodes too: they are resolved recursively
    (nesting is limited to 128 levels, then `EXPORT`) and their weight is the number of documents they contain;
    folders without documents are skipped. Files that are not Markdown → `SkippedNonMarkdown` (only when a canvas
    lists them); `.md` pieces that are not loaded → `MissingDocument`; nothing left → `EmptyCanvas`.
  * `Alphabetical`: by path. `Spatial`: reading order by `(y, x, path)` (the only ordering that looks at positions).
  * `Connections` and `ReadingFlow` use the same resolver (an arrow means "next"); `ReadingFlow` exists so the Book
    domain can ask for the order together with the per-connection report.

**The connection resolver** (`export/linearize.rs`; specification: `Blueprint/Backend/Docs/Linearization-Spec.md`).
Positions are never used: the only tie-break is the id of nodes (paths) and arrows (connection ids). The result is a
function of the graph, the weights and the ids, never of storage or creation order.

1. **Prepare.** Self-loops, edges to pieces that are not nodes and ignored pieces are dropped; several arrows between
   the same pair are one adjacency (the smallest id names it and all of them share its status). Cycles are broken:
   in each strongly connected component a DFS starts at the smallest path, follows arrows in id order, and the back
   edges are removed → `CycleBroken` (path = the component's smallest piece) and the arrow is `overridden` with
   reason `cycle_resolution`. These are the only arrows that are not respected.
2. **Routes.** The document is a family of complete source-to-sink routes covering every arrow at minimum total length:
   a minimum-cost flow with lower bounds (exact integer arithmetic, canonical optimum = lexicographically smallest
   flow by arrow id). A node can appear several times: a merge repeats what follows it, a split repeats what precedes
   it, and a balanced graph repeats nothing beyond its degrees. There is no cap on repetition and no arrow is sacrificed;
   in an optimal family no two routes are equal, so there are at most `|E|` routes and `|E|·|V|` occurrences.
3. **Order.** At each node the arriving and leaving units are paired by weight (heavy arms meet heavy arms, ties by
   id). Routes are sorted by `(−weight, node ids)`. Each weakly connected component is a block, blocks are sorted by
   `(−heaviest route weight, smallest id)`; more than one block → `DisconnectedComponents`. Folder nodes are replaced
   by their own resolved sequence afterwards, so inner resolutions are never redone.

**Warnings** (`ExportWarning`, wire `{ "kind": "...", ... }`):

| `kind` | Fields |
|---|---|
| `missing_document`, `skipped_non_markdown`, `empty_canvas`, `cycle_broken` | `path` |
| `branch` | `path`, `targets[]` (declared, not emitted: a split is normal and is covered by repetition) |
| `merge` | `path`, `sources[]` (declared, not emitted, same reason) |
| `disconnected_components` | `roots[]` (one representative piece per component) |

**Reading-order report** (`canvas_reading_order`): `ReadingOrderReport { paths, warnings, edge_resolutions }`.
`paths` are the Markdown document occurrences in reading order (folders expanded, paths may repeat).
`edge_resolutions` has one `{ connection_id, status: "respected" | "overridden", reason }` per connection of the
requested canvas, sorted by id; `reason` is `"cycle_resolution"` when the arrow was cut to break a cycle (the only
case in which an arrow is not respected) and `null` otherwise. The frontend paints overridden
arrows differently.

**Report:** `ExportReport { documents, total_bytes, warnings }` (`total_bytes` = size of the output file).

#### Markdown output

* Line endings normalized to LF; documents joined with `\n\n---\n\n`; output ends with one newline.
* `number_chapters`: every top-level `# Title` heading becomes `# Chapter N: Title`, the counter continuing
  across documents. Fenced code blocks (``` and ~~~) are respected — `#` lines inside them are never touched.
  Only level-1 headings are numbered.
* `include_toc`: a `## Table of Contents` list at the top. Each entry is the document's first heading (after
  numbering) linking to a **GitHub-style anchor** (lower-case, punctuation removed, spaces → `-`, duplicates
  `-1`, `-2`…, computed over *every* heading of the output). A document without any heading is listed by its
  file name, without a link.

#### DOCX output

Built from a real Markdown parse (`pulldown-cmark`), not text substitution:

| Markdown | Word |
|---|---|
| `#`…`######` | Styles `Heading1`…`Heading6` (no literal `#`) |
| `*em*`, `**strong**`, `~~strike~~` | italic, bold, strikethrough runs |
| `` `code` `` and fenced code | monospace (Courier New); code block lines kept verbatim |
| Bullet / numbered lists | real Word numbering (up to 6 levels; each ordered list restarts at 1) |
| `> quote` | `Quote` style with indentation |
| `---` | centered `———` paragraph |
| Task list items | ☐ / ☑ prefix |
| Raw HTML | dropped |

Each document starts on a new page. With `include_toc` a **Contents** page lists the document titles (a plain
list; no page numbers).

### 5.9 `project`

#### `Project`

An open project. `Project::open(root, git, config)`:

1. Canonicalizes `root` (`NOT_A_PROJECT` if missing or not a directory).
2. `git.open_or_init(root)`.
3. Scans the tree (`.gitignore` respected), loads every loadable file, fills the store, sets the tree.
4. Computes the initial git status and the "uncommitted" counter.
5. Starts the persistence worker, the watcher and four background tasks.

| Method | Behavior |
|---|---|
| `state()`, `root()`, `subscribe()` | Access to the store, the root, and a `broadcast::Receiver<DomainEvent>` |
| `info()` | `ProjectInfo { path, name, branch, tree, dirty }` |
| `flush()` | Writes everything pending; returns the first error since the last flush |
| `close()` | Cancels tasks, stops the watcher, **final flush**, stops the worker. Closes even if the flush reports an error (which is returned). Idempotent. |
| `reconcile()` | Forces a full comparison with the disk |
| `status()` | Recomputes git status and updates the uncommitted counter |
| `commit(message, author)` | **Flushes first** (fails with the flush error, e.g. an unresolved conflict), commits, refreshes status |
| `log`, `diff`, `file_history`, `file_at`, `blame` | Git read operations (blocking work off the async runtime) |
| `checkout_parallel(commit)` | Flushes, exports into the sibling folder `"<project name> (version <short id>)"` and returns its path; an existing folder is returned as is. The folder is never inside the project, so the watcher and scans never see it. |
| `restore(commit)` | Flushes, runs git restore, re-syncs memory (`invalidate_disk_stamps` + `reconcile`, which emits per-file `external_change` events), refreshes status |
| `remote_config`, `add_remote`, `set_remote_url`, `remove_remote`, `set_default_remote` | Repository remote settings, delegated through `GitBackend` |
| `push()` | Backend resolves the default, pushes, schedules a status refresh |
| `pull()` | Flushes, backend resolves the default and pulls; if updated re-syncs memory; merges in-memory conflicts into `PullReport.conflicts` |
| `export(options, format)` | Runs the export from memory |

#### Background tasks

| Task | Behavior |
|---|---|
| `fs_loop` | Receives watcher events; `Bulk` → `reconcile`, others → `on_fs_event` (in `spawn_blocking`); requests a status refresh |
| `reconcile_loop` | Every 30 s, a full `reconcile` — skipped while any write is in flight |
| `resync_loop` | Every 1 s, `resync_persist_queue()` |
| `status_loop` | Waits for a "something changed" signal (persist completion, fs event, push/pull), then 2 s of quiet, then refreshes git status and updates `UncommittedChanged`. A 10 s safety tick refreshes only when the cache was invalidated. |

#### `App`

Application-wide state: at most one open project, a git-backend factory, the recent-projects store, a
`ProjectConfig`.

| Method | Behavior |
|---|---|
| `current()` | The open project or `NO_PROJECT_OPEN` |
| `open(path)` | If another project is open it is flushed first; **if that flush fails the old project stays open** and the error is returned. Then it is closed, the new one opened, and added to the recents. |
| `create(path)` | The folder must not exist or be empty (`ALREADY_EXISTS` otherwise); creates it and opens it (git init on open). |
| `close(force)` | Without `force`, a failing flush keeps the project open and returns the error. With `force` it closes regardless (used at app exit). Closing twice is fine. |
| `recent()`, `new_git()` | Recents store; a fresh git backend (used by `git_clone`, which needs no project) |

#### `RecentProjects`

JSON list at `<app config dir>/recent_projects.json`: `[{ "path", "name", "last_opened_ms" }]`, most recent first,
capped at 20, de-duplicated by path. Written atomically; a missing or corrupt file is treated as an empty list.
Over IPC each entry also reports `exists` (whether the folder is still there).

### 5.10 `ipc`

The only module that depends on Tauri (besides `lib.rs`). Commands are thin: parse arguments, call the
domain, return. Highlights:

* `dto.rs` — wire types that are not plain domain types: `DirEntryDto`, `ProjectInfoDto`, `FileDto`,
  `RecentProjectDto`, `ExportOptionsDto` (+ `ExportSourceDto`). `path_arg("")`/`"."` mean the root (only used
  by `file_list`); `file_arg` rejects it.
* `events.rs` — channel-name constants, `event_name(&DomainEvent)`, and `spawn_event_bridge(app, rx)`.
  The bridge emits every event; if its receiver lags it emits `project:resync` (instead of dying) and keeps
  running; emit failures are logged, never panic. `project_open`/`project_create` start one bridge per
  project; it ends when the project is dropped.
* `mod.rs` — `COMMAND_NAMES`, `register_commands(builder)` (the single `generate_handler!` list) and
  `new_app_state(config_dir)`.

Tauri converts JavaScript argument names from camelCase to Rust snake_case (`authorName` → `author_name`);
`tests/contract.rs` verifies every command's argument names against `commands.ts`.

### 5.11 `lib.rs`

The composition root. `run()` builds the Tauri app with the dialog plugin, registers all commands and manages
the `Arc<App>` state (config dir = the app's config directory). Registered plugins: **dialog** (folder picker /
"save as") and **opener** (open a file in the external editor, reveal in the file manager); the capability file
grants `core:default`, `dialog:default`, `opener:default`, `opener:allow-reveal-item-in-dir` and
`opener:allow-open-path` (scope `**`). **Graceful shutdown:** on `ExitRequested` the
exit is prevented once, the open project is closed with `close(true)` (final flush) under a **5 s timeout**,
errors/timeouts are logged to stderr, then `app.exit(0)` is called and allowed through (no exit loop).

---

## 6. IPC reference

The backend registers **36 commands** (`COMMAND_NAMES` in `ipc/mod.rs`). All are invoked through `invokeBackend(command, args)` (a thin wrapper over Tauri's `invoke`). Argument
names below are the JavaScript names; **rejections are `MosaicErrorPayload`** objects (`{ code, message, details }`)
which the bridge converts to `MosaicBackendError`. Every command except `project_open`, `project_create`, `project_close` (a no-op
without a project), `project_recent_*` and `git_clone` fails with `NO_PROJECT_OPEN` when no project is open.

### 6.1 Project

| Command | Arguments | Returns | Notes |
|---|---|---|---|
| `project_open` | `path` | `ProjectInfo` | Flushes and closes the current project first. `NOT_A_PROJECT` if the path is not a directory. Initializes Git if needed. Starts event forwarding. |
| `project_create` | `path` | `ProjectInfo` | Folder must be missing or empty, else `ALREADY_EXISTS`. |
| `project_close` | `force?` | `void` | Flushes; if the flush fails the project stays open and the error is returned. With `force: true` it closes regardless (unsaved/conflicted changes are lost). |
| `project_flush` | — | `void` | Writes everything pending; first error since the last flush (e.g. `CONFLICT`). |
| `project_dirty_summary` | — | `DirtySummary` | `{ pending_writes, in_flight }` |
| `project_tree` | — | `DirEntryDto[]` | Whole tree, from memory. |
| `project_reconcile` | — | `ReconcileReport` | Forces a full disk comparison (normally automatic). |
| `project_recent_list` | — | `RecentProject[]` | Works without a project. |
| `project_recent_remove` | `path` | `void` | Works without a project. |

`ProjectInfo` = `{ path, name, branch: string \| null, tree: DirEntryDto[], dirty: DirtySummary }`.

### 6.2 Files and directories

| Command | Arguments | Returns | Errors / notes |
|---|---|---|---|
| `file_read` | `path` | `string` | `NOT_FOUND` if not loaded. Binary/too-large files return `""`. |
| `file_snapshot` | `path` | `FileDto` | Content plus `{ on_disk_hash, dirty, conflicted, read_only }`. |
| `file_write` | `path`, `content` | `void` | Memory first; saved in the background. `NOT_FOUND`, `UNSUPPORTED` (read-only / not loaded). Call it on every edit — the backend coalesces. |
| `file_create` | `path` | `void` | `ALREADY_EXISTS`, `NOT_FOUND` (missing parent). |
| `file_rename` | `from`, `to` | `void` | Files or folders; a renamed folder takes its canvases with it. `NOT_FOUND`, `ALREADY_EXISTS`, `INVALID_PATH` (also for anything inside `.mosaicplus/`). |
| `file_delete` | `path` | `void` | Recursive; disk side goes to the OS trash; canvases of deleted folders are deleted too. `INVALID_PATH` inside `.mosaicplus/`. |
| `file_list` | `dir` | `DirEntryDto[]` | Direct children; `""` or `"."` is the root. `.mosaicplus/` is never listed. |
| `dir_create` | `path` | `void` | `ALREADY_EXISTS`, `NOT_FOUND`, `INVALID_PATH` inside `.mosaicplus/`. |
| `file_resolve_conflict` | `path`, `resolution` (`"keep_mine"` \| `"take_theirs"`) | `void` | No-op if the file is not conflicted. |

### 6.3 Canvas

`folder` is a project-relative folder; **`""` is the project root**, which has a canvas like any other folder.

| Command | Arguments | Returns | Errors / notes |
|---|---|---|---|
| `canvas_load` | `folder` | `CanvasMeta` | `NOT_FOUND` (no canvas saved yet), `INVALID_METADATA`. Tolerates dangling pieces. |
| `canvas_reading_order` | `folder` | `ReadingOrderReport` | Reading flow of the folder's graph, from memory; works without a saved canvas ([§5.8](#58-export)). `NOT_FOUND` if the folder does not exist. |
| `canvas_save` | `folder`, `meta` | `void` | Validates; rejects dangling pieces and invalid values with `INVALID_METADATA`; `INVALID_PATH` for hidden folders. Never touches Git. |
| `canvas_create` | `folder` | `CanvasMeta` | Creates the folder if needed; `ALREADY_EXISTS` if a canvas is already there. |

### 6.4 Git

| Command | Arguments | Returns | Notes |
|---|---|---|---|
| `git_status` | — | `GitStatus` | Also updates the uncommitted counter. Includes `upstream`, `ahead`, `behind`. |
| `git_commit` | `message`, `authorName`, `authorEmail` | `CommitInfo` | Flushes first. `GIT` error for empty message / nothing to commit; `CONFLICT` if a file is in conflict. |
| `git_log` | `limit`, `offset` | `CommitInfo[]` | Each commit carries `parents`. |
| `git_file_at` | `commit`, `path` | `string` | Content of a file at a commit, read-only, no checkout. `NOT_FOUND` / `UNSUPPORTED` (binary). |
| `git_diff` | `from`, `to` (commit ids) | `DiffResult` | Canvas files carry a semantic `canvas` diff. |
| `git_file_history` | `path` | `CommitInfo[]` | |
| `git_blame` | `path`, `start?`, `end?` | `BlameLine[]` | Both bounds or neither. |
| `git_checkout_parallel` | `commit` | `string` | Absolute path of the exported sibling folder. |
| `git_restore` | `commit` | `void` | Safety snapshot first; HEAD does not move. |
| `git_clone` | `url`, `dest` | `void` | No open project needed. |
| `git_remote_config` | — | `GitRemoteConfig` | Sanitized URLs; explicit and effective default state. |
| `git_remote_add` | `name`, `url` | `void` | Validates name, Git-compatible URL, and credential boundary. |
| `git_remote_set_url` | `name`, `url` | `void` | Updates an existing remote URL. |
| `git_remote_remove` | `name` | `void` | Removes the remote and clears a matching explicit default. |
| `git_remote_set_default` | `name` | `void` | Persists `mosaicplus.defaultRemote` in local `.git/config`. |
| `git_push` | — | `PushReport` | Uses the backend-resolved MosaicPlus default remote. |
| `git_pull` | — | `PullReport` | Uses the default transport plus the branch merge target; `conflicts` non-empty ⇒ merge aborted. |

### 6.5 Export

| Command | Arguments | Returns |
|---|---|---|
| `export_markdown` | `opts: ExportOptions` | `ExportReport` |
| `export_docx` | `opts: ExportOptions` | `ExportReport` |

```ts
ExportOptions = {
  source: { type: "folder"; folder: string } | { type: "explicit_order"; paths: string[] };
  ordering?: "connections" | "spatial" | "alphabetical" | "reading_flow";  // default "connections"
  include_toc?: boolean;       // default false
  number_chapters?: boolean;   // default false
  output: string;              // absolute path on the machine running the app
}
```

### 6.6 Events

Subscribe with `listenBackendEvents({...})` (one cleanup function). Payloads are the serialized `DomainEvent`
(including its `type` field).

| Channel | Payload | Meaning |
|---|---|---|
| `file:saved` | `{ type: "file_saved", path }` | A write reached the disk |
| `file:save-failed` | `{ type: "save_failed", path \| null, kind, message }` | `kind`: `write_failed`, `drift_detected`, `operation_failed`, `cancelled` |
| `file:external-change` | `{ type: "external_change", path, kind }` | `Modified`/`Created`/`Removed`; memory already updated, refresh the editor |
| `file:conflict` | `{ type: "conflict", path, kind }` | Unsaved edits collide with the disk — ask the author, then `file_resolve_conflict` |
| `project:dirty-changed` | `{ type: "dirty_changed", count }` | Files with unsaved changes |
| `project:uncommitted-changed` | `{ type: "uncommitted_changed", count }` | Changes not yet committed to Git |
| `project:tree-changed` | `{ type: "tree_changed" }` | Reload `project_tree` |
| `project:resync` | `null` | The event queue overflowed: reload tree, dirty summary and open files |

### 6.7 Error codes

`IO`, `INVALID_PATH`, `INVALID_METADATA`, `NOT_FOUND`, `ALREADY_EXISTS`, `UNSUPPORTED`, `GIT`, `CONFLICT`,
`NOT_A_PROJECT`, `NO_PROJECT_OPEN`, `AUTH_REQUIRED`, `EXPORT`, `INTERNAL`. `details` shapes are listed in
[§5.1](#51-error). Rust and `types.ts` must declare exactly the same set (checked by the contract tests).

### 6.8 Wire types (summary)

Defined in `src/backend/types.ts`; the Rust side serializes to exactly these shapes.

| TypeScript | Fields |
|---|---|
| `DirEntryDto` | `path`, `kind: "File"\|"Dir"`, `size`, `modified_ms` |
| `DirtySummary` | `pending_writes`, `in_flight` |
| `CanvasMeta` | `folder`, `schema_version`, `pieces: Record<path, PieceLayout>`, `connections`, `view_state` |
| `PieceLayout` / `ViewState` | `x,y,w,h,collapsed` / `pan_x,pan_y,zoom` |
| `Connection` | `id`, `from`, `to`, `label` |
| `CommitInfo` | `id`, `short_id`, `message`, `author{name,email}`, `timestamp` (s), `parents[]` |
| `GitStatus` | `branch`, `upstream`, `ahead`, `behind`, `modified[]`, `added[]`, `deleted[]`, `untracked[]` |
| `DiffResult` / `FileDiff` | `files[]` / `path`, `textual`, `canvas \| null` |
| `CanvasDiff` | `added_pieces`, `removed_pieces`, `moved[{path,from,to}]`, `connections_added`, `connections_removed` |
| `BlameLine` | `line_number`, `commit`, `author`, `timestamp`, `content` |
| `PushReport` / `PullReport` | `updated, commits_pushed` / `updated, commits_pulled, conflicts[]` |
| `ExportReport` | `documents`, `total_bytes`, `warnings[]` |
| `ReadingOrderReport` | `paths[]`, `warnings[]`, `edge_resolutions[]` |
| `EdgeResolution` | `connection_id`, `status: "respected"\|"overridden"`, `reason: string \| null` |
| `ReconcileReport` | `scanned`, `drift_resolved`, `conflicts` |
| `FileDto` | `path`, `content`, `on_disk_hash`, `dirty`, `conflicted`, `read_only` |
| `RecentProject` | `path`, `name`, `last_opened_ms`, `exists` |

---

## 7. Key flows

### 7.1 Editing a file

```text
file_write(path, text)
  └─ store.write_file: hash → update memory → Clean→Dirty → dirty_changed(count)
       └─ try_send(Write{snapshot, hash, expected_disk_hash})   (in_flight = true)
            └─ worker coalesces; after 500 ms quiet (or 3 s max) →
                 ensure_within_root → drift check → write_atomic (≤ 2 retries)
                   └─ on_saved → store.on_persist_completed
                        └─ latest hash? Clean + dirty_changed(count-1), file_saved
                           └─ status_loop: 2 s quiet → git status → uncommitted_changed
```

Typing 100 characters in a second produces 100 `file_write` calls, **one** disk write, and one pair of
`dirty_changed` events.

### 7.2 External edit while the author has unsaved work

1. The watcher reports `Modified` (or the write's drift check fires first for a queued write).
2. `decide` sees: Dirty + disk hash ≠ memory ≠ last known → `ConflictModified`.
3. The entry becomes Conflicted, `conflict` is emitted **once**, memory is untouched, nothing is enqueued.
4. The author picks: `keep_mine` (overwrite the disk with the buffer) or `take_theirs` (reload from disk).

Had the file been Clean, the change would simply have been reloaded with `external_change: Modified`.

### 7.3 Renaming a folder that has canvases

`file_rename("chapters", "story")` → memory: files, tree and the cached canvases (paths rewritten) move, and so
does the canvas mirror (`.mosaicplus/canvases/chapters/**` → `.mosaicplus/canvases/story/**`) → queue:
`Rename(chapters→story)`, then `Rename(.mosaicplus/canvases/chapters → .mosaicplus/canvases/story)`; pending writes
under the old names are flushed *before* the renames by the worker; dirty entries are re-queued under their new
names. Canvases keep loading because they store piece paths relative to their folder. Deleting a folder is
symmetrical: `Delete(chapters)` then `Delete(.mosaicplus/canvases/chapters)` (both to the OS trash).

### 7.4 Commit

`git_commit` → `flush()` (disk now equals memory; an unresolved conflict aborts here with `CONFLICT`) →
`git.commit` on a blocking thread → refresh status → `uncommitted_changed`.

### 7.5 Restore a version

`git_restore(commit)` → flush → snapshot ref `refs/mosaic/pre-restore/<ts>` → force working tree to the
commit → `invalidate_disk_stamps` + `reconcile` (every changed file is reloaded or dropped, new files added;
the frontend receives `external_change`/`tree_changed`) → status refresh. HEAD is unchanged; the author
commits the restored state if desired.

### 7.6 Pull

`git_pull` → flush → refuse if uncommitted changes → fetch → fast-forward / merge (aborted on conflict) →
if updated, re-sync memory → merge conflicted paths into the report → refresh status.

### 7.7 Closing

`project_close` / switching project: flush (abort and keep open on failure) → cancel tasks → stop watcher →
final flush → stop worker. At application exit the same sequence runs with `force` under a 5 s timeout.

---

## 8. On-disk formats

### 8.1 Project layout — everything the app writes lives in `.mosaicplus/`

```text
<project>/
├── .git/                                       # real Git repository
├── .mosaicplus/                                # app data (hidden from the author's tree; commit it)
│   ├── book.json                               # Book settings (written by the frontend)
│   └── canvases/
│       ├── .canvas.json                        # canvas of the project root
│       └── <folder>/
│           ├── .canvas.json                    # canvas of <folder>
│           └── <sub-folder>/.canvas.json       # …the tree mirrors the project's folders
├── <folder>/…                                  # the author's files, nothing else
└── intro.md
```

* `.mosaicplus/` is meant to be **committed**: canvases are versioned together with the text, and a clone opens
  with every canvas in place.
* Renaming or deleting a folder renames or deletes its mirror in the same operation ([§7.3](#73-renaming-a-folder-that-has-canvases)).
* There is no compatibility with the former layout (`<folder>/<folder>.json` and a root `book.json`): those files
  are ordinary, ignored files now.

### 8.2 Canvas file — `.mosaicplus/canvases/<folder>/.canvas.json`

Sorted keys, 2-space indentation, LF, trailing newline; numbers are written as floating point; piece and
connection paths are relative to the canvas folder (for the root canvas, root-relative).

```json
{
  "connections": [
    { "from": "john.md", "id": 1, "label": "sister", "to": "anna.md" }
  ],
  "pieces": {
    "anna.md": { "collapsed": true, "h": 240.0, "w": 320.0, "x": 400.0, "y": 10.5 },
    "john.md": { "collapsed": false, "h": 240.0, "w": 320.0, "x": 0.0, "y": 0.0 }
  },
  "schemaVersion": 1,
  "viewState": { "panX": 0.0, "panY": 0.0, "zoom": 1.0 }
}
```

Note: the **file** uses camelCase keys (`schemaVersion`, `viewState`, `panX`); the **wire** format used over IPC
uses snake_case (`schema_version`, `view_state`, `pan_x`).

### 8.3 Book settings — `.mosaicplus/book.json`

Written by the frontend through `file_write` (debounced); the backend only stores it. Current shape:
`{ "version": 2, "sourceFolder": "chapters" | "" | null, "includeToc": true, "numberChapters": true }`, where
`sourceFolder` is the canvas whose graph defines the manuscript (`""` is the project root, `null` is none).

### 8.4 Temporary files

Atomic writes create `.mosaic-tmp-*` files next to the target. They are ignored by the watcher, by scans and by
Git (the rule is added to `.git/info/exclude`, never to `.gitignore`).

### 8.5 Git refs created by the backend

| Ref | Purpose |
|---|---|
| `refs/mosaic/pre-restore/<unix-ts>[-n]` | Safety snapshot taken before each restore |

### 8.6 Recent projects — `<app config dir>/recent_projects.json`

```json
[ { "path": "/home/ana/My Book", "name": "My Book", "last_opened_ms": 1730000000000 } ]
```

---

## 9. Configuration and tunables

`ProjectConfig` (defaults) and constants:

| Setting | Default | Where | Meaning |
|---|---|---|---|
| `persist.debounce` | 500 ms | `PersistOptions` | Quiet time before a pending write is flushed |
| `persist.max_wait` | 3 s | `PersistOptions` | Maximum a write can be postponed by continuous edits |
| `persist.max_retries` | 2 | `PersistOptions` | Retries for a failed write (50 ms backoff) |
| `persist.verify_on_write` | true | `PersistOptions` | Drift check before overwriting |
| `reconcile_interval` | 30 s | `ProjectConfig` | Periodic full reconcile (skipped while writes are in flight) |
| `resync_interval` | 1 s | `ProjectConfig` | Retry of deferred/needs-enqueue commands |
| `status_debounce` | 2 s | `ProjectConfig` | Quiet time before git status is recomputed |
| status safety tick | 10 s | `tasks.rs` | Refresh when the cache was invalidated |
| failed-write retry delay | 5 s | `store/state.rs` | Before a `write_failed` entry is re-queued |
| `MAX_LOAD_BYTES` | 5 MiB | `store/state.rs` | Larger files load read-only |
| queue capacity | 1024 | `project/mod.rs` | Persistence, event and watcher channels |
| watcher debounce / bulk threshold | 400 ms / 64 events | `fs/watch.rs` | |
| recent projects cap | 20 | `project/recent.rs` | |
| shutdown timeout | 5 s | `lib.rs` | |

Tests use much shorter intervals through `ProjectConfig`.

---

## 10. Concurrency model

* **Runtime:** Tokio. Every disk and Git operation runs in `spawn_blocking`; commands never block the async
  runtime. Store methods called directly from commands are in-memory only.
* **Persistence worker:** a single task per project; the only writer to disk for document content.
* **Locking rules** (to rule out deadlocks):
  * No `DashMap` guard is held across an `.await` or while sending on a channel; events are collected and
    emitted after guards drop.
  * The tree lock and file-entry guards are not held at the same time.
  * The `deferred` queue lock is never held while sending on the persistence channel.
  * Channel sends from synchronous code are always `try_send`.
* **Ordering:** commands are enqueued in the order the store accepts them; the worker is a single consumer, so
  disk order equals issue order. Back-pressure falls back to the ordered `deferred` queue.
* **Foreign threads:** the notify callback uses `try_send` only.
* **Events:** `tokio::sync::broadcast`; a slow consumer lags (and is told to resync) rather than blocking
  producers.

---

## 11. Testing and quality gates

| Suite | What it proves |
|---|---|
| Unit tests (166) | `error` shapes · `paths` rejection/normalization/serde and the `.mosaicplus/` layout mapping · `fs` atomic writes, permissions, hashing, classification, scan, symlink defense, real watcher · `canvas` round-trip (including the root canvas), determinism, version check, validation, diff · `persist` coalescing, debounce/max-wait, flush, drift, retries, ordering, shutdown/cancel, symlink refusal · `store` state machine, counters, rename/delete recursion, back-pressure ordering, conflicts, reconcile, canvas rules, the hidden and protected app folder, root canvas, canvas mirror on rename/delete · `git` against temp repos and a local bare remote (diverged merge, aborted conflicts, restore snapshot, parallel checkout, auth redaction/provider) · `export` ordering, reading flow (chains, merges, cycles, components, edge resolutions), numbering, TOC anchors, DOCX validity · `project` integration with real worker/watcher/git, JSON files only inside `.mosaicplus/` on disk, canvases surviving a reopen, folder rename/delete moving or removing canvases on disk, export of the project root |
| `tests/architecture.rs` (4) | Dependency graph, `tauri` only in `ipc`, `std::fs` only in `fs` (+2 exceptions), no panicking shortcuts or `unsafe` in production code |
| `tests/contract.rs` (9) | JSON keys of every wire type vs `src/backend/types.ts`; enum values vs TS unions; error codes (exact set); event tags; every command in `commands.ts` exists, is registered, and has the same argument names; `src/lib/paths.ts` and `paths::layout` agree on the `.mosaicplus/` layout. The tests read the real frontend files — there are no copies to keep in sync |
| `tests/e2e.rs` (1) | create → canvas → edit → flush → commit → export (arrow order, MD + DOCX) → external edit → canvas folder rename (mirror moves) → restore → close with unsaved edit → reopen |

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --lib -- -D warnings -W clippy::unwrap_used -W clippy::expect_used \
                      -W clippy::panic -W clippy::indexing_slicing
cargo test --lib --test architecture --test contract --test e2e      # with Tauri
cargo test --no-default-features --lib                               # domain only, no WebKit
```

**Definition of done** for a backend change: the gates above pass on Linux; no platform-specific code path exists
without a `#[cfg]` and a test; and the end-to-end journey still passes — create a project → create folders and
canvases (root included) → create and edit pieces → autosave reaches the disk → commit → edit externally while
clean (event) and while dirty (conflict, resolved both ways) → commit → restore an older version → export Markdown
and DOCX → close with pending writes flushed.

Not covered by automated tests: launching a real window and a real IPC round-trip, Windows/macOS behavior, and
remote Git over HTTPS/SSH.

---

## 12. Extending the backend

### Add a command

1. Implement the domain behavior in `store`/`project` (with tests).
2. Add a `#[tauri::command] pub async fn …` in the matching file under `ipc/commands/` (with a doc comment).
3. Add it to `COMMAND_NAMES` and to the `generate_handler!` list in `ipc/mod.rs`.
4. Add the wrapper to `src/backend/commands.ts` (and any new type to `types.ts`). `tests/contract.rs` reads those
   files directly and fails if the command names or argument names do not match.

### Add an event

Add a `DomainEvent` variant (with `#[serde(tag = "type", rename_all = "snake_case")]` semantics), map it in
`ipc/events.rs::event_name`, add the channel to `BackendEventMap` and its interface to `types.ts`, and extend
`listenBackendEvents`.

### Add a canvas schema version

Today only version 1 is read and there is no migration code. To introduce version 2: bump
`CURRENT_SCHEMA_VERSION`, extend the on-disk struct in `canvas/schema.rs`, and — if existing projects must keep
opening — add a small migration step in `CanvasMeta::from_json` that upgrades older files before validation (the file
is rewritten with the new version at the next save), with a test for each supported old version.

### Change where the app keeps its files

Only `paths/layout.rs` knows the layout. Change it there, update `src/lib/paths.ts` (the contract test compares the
two), and decide what happens to files in the old layout (today: they are ignored).

### Provide Git credentials

Implement `CredentialsProvider` (for example backed by the OS keychain) and build the backend with
`Git2Backend::with_credentials(Arc::new(provider))` in `ipc::new_app_state`. Push, pull and clone will then use it
whenever the caller passes `GitAuth::None`.

### Replace Git

Implement `GitBackend` and return it from the factory passed to `App::new`. Nothing else depends on `git2`.

### Add an export format

Add a renderer next to `markdown.rs`/`docx.rs`, a variant in `ExportFormat`, and a command; ordering, warnings and
atomic output are shared.

---

## 13. Frontend usage examples

```ts
import { backend, listenBackendEvents, MosaicBackendError } from "./backend";

// Open a project and subscribe to its events
const info = await backend.project.open("/home/ana/My Book");
const stop = await listenBackendEvents({
  "project:dirty-changed": (e) => setUnsaved(e.count),
  "project:uncommitted-changed": (e) => setUncommitted(e.count),
  "project:tree-changed": async () => setTree(await backend.project.tree()),
  "file:external-change": async (e) => { if (e.path === current) setText(await backend.files.read(e.path)); },
  "file:conflict": (e) => openConflictDialog(e.path, e.kind),
  "file:save-failed": (e) => toast(`Could not save ${e.path ?? ""}: ${e.message}`),
  "project:resync": async () => reloadEverything(),
});

// Editing: call on every change; the backend debounces and coalesces
await backend.files.write("chapters/one.md", text);

// Resolving a conflict
await backend.files.resolveConflict("chapters/one.md", "keep_mine"); // or "take_theirs"

// Canvas
const meta = await backend.canvas.load("chapters");
meta.pieces["chapters/one.md"].x = 120;
await backend.canvas.save("chapters", meta);

// The project root has a canvas too: folder ""
const rootCanvas = await backend.canvas.load("").catch(() => null); // NOT_FOUND until it is first saved

// Reading order of a canvas (what the Book domain shows), with per-arrow status
const flow = await backend.canvas.readingOrder("chapters");
flow.edge_resolutions.filter((r) => r.status === "overridden");

// Commit (flushes first)
await backend.git.commit("First draft", { name: "Ana", email: "ana@example.com" });

// Export in connection order with TOC and chapter numbers
const report = await backend.export.docx({
  source: { type: "folder", folder: "chapters" },
  include_toc: true,
  number_chapters: true,
  output: "/home/ana/Documents/book.docx",
});
report.warnings.forEach((w) => console.warn(w.kind, w.path));

// Error handling by code
try {
  await backend.git.commit("x", author);
} catch (e) {
  if (e instanceof MosaicBackendError && e.code === "CONFLICT") promptToResolve(e.details?.path);
  else throw e;
}

stop(); // remove listeners
```

---

## 14. Limitations and known gaps

* **Remote Git credentials:** `ipc::new_app_state` builds `Git2Backend::new()` without a provider (no
  keychain). Push/pull/clone use `GitAuth::None` and whatever default credentials libgit2/system Git can use;
  HTTPS tokens and SSH keys are not configurable in MosaicPlus. Do not embed credentials in new remote URLs.
  Existing remote display URLs are sanitized before IPC serialization; credential helpers or an OS-backed secure
  store require a separate implementation ([§12](#12-extending-the-backend)).
* **Renaming a piece** does not rewrite canvases that reference it; the frontend must save the canvas with the new
  path (saving rejects dangling pieces, so stale keys must be replaced).
* **Canvas diff** ignores size, collapsed state and viewport.
* **`file_history`** does not follow renames.
* **DOCX:** the table of contents is a plain list (no page numbers or Word field); raw HTML in Markdown is dropped.
* **Memory model:** only `.md` files and the app files in `.mosaicplus/` (book settings, canvases) are editable
  through the store; other files are visible in the tree but cannot be read or written through the IPC file commands.
* **`behind`** only changes on pull (there is no fetch-only command).
* **Hidden folders have no canvas** (a folder whose name starts with `.` is not part of the structure).
* **No backward compatibility** with the former file layout or with canvas schema v0 while the application is in its
  test phase.
* **Reading flow may repeat pieces:** junction pieces are repeated as context for lighter branches, and a heavier
  chain can override an arrow (reported in `edge_resolutions`).
* **Large/binary files** (> 5 MiB, non-UTF-8, binary) are read-only.
* **One project at a time** per application instance.
* **Platforms:** developed and tested on Linux; the path handling and watcher code are written to be portable but
  Windows/macOS were not exercised. The OS trash must be available for `file_delete` to succeed.
* **Logging:** the backend emits `tracing` events but installs no subscriber; add one in your binary to see them.
* **Doctests** require `rustdoc` (none exist today).

### Troubleshooting

| Symptom | Likely cause |
|---|---|
| A file keeps showing as conflicted | Another program keeps rewriting it; resolve with `take_theirs`, or close the other program |
| `save_failed` with `write_failed` repeatedly | Disk full, read-only folder, or permissions; the entry stays Dirty and is retried every ≥ 5 s |
| `CONFLICT` from `git_commit` / `project_flush` | A file is in conflict; resolve it first |
| `git_pull` reports `conflicts` and nothing changed | The merge was aborted on purpose; commit/merge manually or resolve upstream |
| `file_delete` fails with `IO` | The OS trash is unavailable; the file was **not** deleted |
| New file on disk does not appear | Ignored by `.gitignore`, name invalid for `ProjectPath`, or inside `.git`; run `project_reconcile` |
| Frontend state looks stale after heavy activity | `project:resync` was emitted; reload tree, counters and open files |
