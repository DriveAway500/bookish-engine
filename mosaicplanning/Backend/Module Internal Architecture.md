

This document specifies, for each module defined in the previous architecture, the Rust crates it will depend on and its internal structure. The goal is to keep each module's crate dependencies aligned with its responsibility: leaf modules depend on almost nothing, domain modules depend on focused, single-purpose crates, and orchestration modules compose without adding new external dependencies.

---

### Module: error

**Crates.**

- `thiserror` — derive macro for the error enum, generating `Display` and `Error` implementations without boilerplate.
- `serde` — for serializing the error type across the IPC boundary.
- `git2` — only for the `Error` type in the `Git` variant; no Git operations are performed in this module.

**Internal architecture.**

The module contains a single file, `error.rs`, holding the `MosaicError` enum and the `MosaicResult<T>` alias. Each variant carries the minimal context needed for the frontend to display a meaningful message: the path for I/O errors, the operation name for Git errors, the conflict kind for conflicts. The `Serialize` implementation maps the enum to a stable `{ code, message, details }` structure. No submodules are needed; the module is small by design.

---

### Module: paths

**Crates.**

- `std::path` — the only dependency for path manipulation.
- `serde` — for serializing `ProjectPath` and `DirEntry` when they cross IPC.
- `blake3` — not used directly here; the hash type is referenced in `DirEntry` only if the entry needs to carry it, which it does not. The `paths` module therefore avoids depending on hashing.

**Internal architecture.**

Two files: `project_path.rs` for the `ProjectPath` newtype and its constructor, accessors, and resolution operation; and `dir_entry.rs` for the `DirEntry` and `EntryKind` types. The constructor performs normalization, rejects absolute paths, and rejects any component equal to `..`. The module has no submodules because the surface is deliberately small: one validated path type and one directory entry type.

---

### Module: fs

**Crates.**

- `notify` — the cross-platform filesystem watcher .
- `notify-debouncer-full` — debouncing layer that merges rename events, suppresses duplicate creates, and handles the atomic-save pattern (temp file creation followed by rename) that editors use . This is preferred over `notify-debouncer-mini` because the full debouncer correctly stitches rename events, which matters for detecting editor saves that replace a file atomically.
- `blake3` — content hashing. BLAKE3 is chosen for its speed and for the fact that the hash is used as an identity check, not for cryptographic security against adversaries .
- `tempfile` — the `NamedTempFile` type for atomic writes: a temporary file is created in the destination directory, written, flushed, and persisted to the final path via rename . This guarantees that a crash cannot leave a partially written `.md` or `.json`.
- `walkdir` — directory traversal for the tree scan.
- `ignore` — optional, for respecting `.gitignore` during the scan. If the project does not need to respect ignore rules for the in-memory tree, `walkdir` alone suffices.

**Internal architecture.**

Four submodules. `atomic.rs` owns the write path: it creates a `NamedTempFile` in the target directory, writes the bytes, calls `sync_all` on the file, persists it to the final path, and on Unix also syncs the parent directory. `read.rs` owns the read path: it opens the file with a size check, reads the bytes, attempts UTF-8 decoding, falls back to lossy decoding and marks the encoding accordingly, computes the BLAKE3 hash, and returns the `ReadResult`. `tree.rs` owns the scan: it walks the project root, filters out the Git internal directory, applies the ignore rules if configured, and produces a flat `Vec<DirEntry>`. `watch.rs` owns the watcher: it constructs a debouncer with a configured timeout (default 300–500 ms), wraps the event callback in a channel sender, and exposes a `WatcherHandle` that stops the debouncer when dropped. The watcher filters `.git/` and any path ending in the temporary suffix used by the atomic writer.

---

### Module: canvas

**Crates.**

- `serde` and `serde_json` — for the metadata schema and its serialization .
- `serde_evolve` — for schema versioning and compile-time verified migrations . The canvas metadata is the artifact most likely to change shape over the product's lifetime; using a migration-aware serialization crate means that a v1 canvas can be read by a v2 application, migrated in memory, and written back at the current version without ad-hoc version-check code scattered through the module.

**Internal architecture.**

Four submodules. `schema.rs` defines the current `CanvasMeta` struct together with the historical representation structs (`CanvasMetaV1`, `CanvasMetaV2`, …) and the migration `From` implementations between them. `validate.rs` contains the semantic rules that cannot be expressed by the type system: positions are finite, connection endpoints reference pieces that exist, labels are non-empty, and the piece paths are consistent with the canvas folder. The validation function accepts a predicate `Fn(&ProjectPath) -> bool` for existence checks so that the module never touches the filesystem. `migrate.rs` is a thin layer that parses raw bytes into the versioned representation, walks the migration chain to the current version, and returns the domain `CanvasMeta`. `diff.rs` implements the semantic comparison: it takes two `CanvasMeta` values and produces a `CanvasDiff` with added pieces, removed pieces, moved pieces, and connection changes. The module depends on no I/O crate.

---

### Module: store

**Crates.**

- `dashmap` — concurrent hash map for the file and canvas maps. The store is read from multiple Tauri command handlers concurrently; `DashMap` provides sharded locking so that reads to different files do not contend .
- `tokio` — for `broadcast` (domain event channel) and `mpsc` (persistence command queue). The store does not perform I/O but it hands commands to the persistence worker through an async channel.
- `blake3` — the hash type is stored in `FileEntry` and compared during conflict detection. The store calls the `fs` module for hashing; it does not import `blake3` directly except for the type alias.
- `serde` — for the domain event payloads.

**Internal architecture.**

Four submodules. `state.rs` defines `ProjectState` and holds the `DashMap` instances, the directory tree in an `RwLock`, the dirty and uncommitted counters as `AtomicUsize`, and the senders for the persistence queue and the domain event broadcast. `files.rs` defines `FileEntry` and implements the in-memory CRUD: read, write, create, rename, delete, and the canvas save operation. Each write operation updates the entry, marks it dirty, increments the counter, emits the appropriate domain event, and enqueues a persistence command; it never waits for the disk. `conflict.rs` implements the logic that runs when a filesystem event arrives: it computes the on-disk hash through the `fs` module, compares it to the entry's recorded `on_disk_hash`, and applies the three-way decision (ignore if equal, update if clean and different, report conflict if dirty and different). `events.rs` defines the `DomainEvent` enum. The store owns no watcher, no Git handle, and no persistence worker; those are injected by the project module.

---

### Module: persist

**Crates.**

- `tokio` — for `mpsc` (consuming the command queue) and `oneshot` (the flush acknowledgement).
- `blake3` — for the content hash carried in the write command; used for coalescing and for the pre-write drift check.
- No filesystem crate is imported directly; the worker calls the `fs` module's atomic write and hash operations.

**Internal architecture.**

Two submodules. `command.rs` defines `PersistCommand` with its four variants and the accompanying types. `worker.rs` implements the background loop. The loop maintains a small pending map keyed by `ProjectPath` so that multiple writes to the same path before the worker processes them are collapsed to the most recent snapshot. When it processes a write, it optionally re-reads the on-disk hash to verify that the file has not changed since the last load; if it has, it surfaces a conflict instead of overwriting. After a successful write, it invokes the completion callback supplied at spawn time, which updates the `on_disk_hash` in the store. The flush command is handled by draining the pending map and acknowledging only when every write has completed. The worker holds no reference to the store; the callback is the only coupling.

---

### Module: git

**Crates.**

- `git2` — the libgit2 bindings. Chosen over `gix` because `gix` does not implement push and its staging API is low-level, whereas the MosaicPlus Git module requires push, pull, commit, and status with a stable API . The binary size increase from libgit2 is acceptable for a desktop application.
- `keyring` — for retrieving credentials from the operating system's native credential store (macOS Keychain, Windows Credential Manager, Linux Secret Service) . The Git module never writes credentials to disk or to the project.
- `serde` — for the commit info, status, diff, and blame DTOs.

**Internal architecture.**

Four submodules. `backend.rs` defines the `GitBackend` trait: every operation the rest of the application needs is a method on this trait, so that the implementation can be swapped without touching callers. `git2_impl.rs` implements the trait against `git2`: open or init a repository, status, commit, log with pagination, diff, file history, blame, parallel checkout into a temporary directory, restore, clone, push, and pull. `status_cache.rs` owns the cached status: a `RwLock<Option<CachedStatus>>` with a query method that returns the cache and an invalidation method that clears it. The cache is recomputed lazily on the next query after invalidation, or eagerly by a background task spawned by the project module. `diff.rs` wraps the textual diff and, when the path is a canvas metadata file, calls `canvas::diff` to produce the semantic layout diff alongside the textual one. The authentication path uses `keyring` to load a token or SSH key and passes it to `git2`'s credential callbacks; it never stores credentials itself.

---

### Module: project

**Crates.**

- No new direct external crates beyond what the composed modules already use. The project module composes the store, persist, fs, git, and canvas modules; it does not need its own filesystem or Git dependency.
- `tokio` — for the spawned tasks (reconciliation loop, status refresh) and for the composite async operations (commit, close, flush-then-restore).
- `serde` — for the recent projects list.

**Internal architecture.**

Three submodules. `lifecycle.rs` implements the open, create, and close operations. `open` performs the scan, reads the documents into the store, initializes Git, spawns the persistence worker with the store's `on_saved` callback, starts the watcher and connects its event stream to the store's conflict handler via a spawned task, and starts the reconciliation interval. `create` performs the same sequence for an empty root. `close` drains the persistence queue, stops the watcher, shuts down the worker, and releases the Git handle in that order. `orchestrator.rs` implements the composite operations: `commit` calls `persist.flush()` and then `git.commit()` and then updates the store's uncommitted counter; `checkout_parallel` flushes, performs the Git operation, and returns the temporary path; `restore` flushes, restores, and reloads the affected files into the store; `pull` flushes, pulls, and reconciles the store against the new working tree. It also implements the periodic reconciliation that calls `store.reconcile()` and the periodic status refresh that invalidates and recomputes the Git status cache. `recent.rs` manages the recent projects list, persisted outside any project in the application's configuration directory.

---

### Module: export

**Crates.**

- `docx-rs` — for DOCX generation. It writes `.docx` packages directly and supports paragraphs, runs, tables of contents, and the formatting needed for a manuscript export .
- `serde_json` — not needed directly; the export module reads document content from the store as strings.
- No Markdown parsing crate is required for Markdown export, because the export operation concatenates the Markdown source documents; it does not render them to another format. If a table of contents is generated, it is generated from the resolved document titles (derived from the first heading line or the file name), not from a full parse.

**Internal architecture.**

Three submodules. `order.rs` implements the order resolution: it accepts either an explicit list of project paths or a canvas folder and resolves the order from the canvas layout. The resolution is a pure function over the `CanvasMeta` and the store's file list; it produces a `Vec<ProjectPath>` and a warning list for referenced documents that no longer exist. `markdown.rs` implements the Markdown export: it iterates the resolved order, reads each document's content from the store, concatenates with separators, optionally emits a table of contents with anchors, and optionally numbers the chapter headings. It writes the result through `fs::atomic`. `docx.rs` implements the DOCX export: it builds a `docx_rs::Docx` from the same resolved order and document contents, optionally adds a table of contents, and packs the result to the destination path. The export module is strictly read-only with respect to the project.

---

### Module: ipc

**Crates.**

- `tauri` — the framework, imported only here and in the composition root.
- `serde` and `serde_json` — for the command request and response DTOs and for the event payloads.
- `tokio` — for the event bridge task.

**Internal architecture.**

Three submodules. `commands/` is a directory with one file per domain: `project.rs`, `files.rs`, `canvas.rs`, `git.rs`, `export.rs`. Each file contains the `#[tauri::command]` functions for its domain, and each function follows the same pattern: validate the input, resolve the `ProjectHandle` from the application state, call the domain module, and map the result to the return type. `dto.rs` holds the request and response types that are not already domain types; it exists to keep the Tauri command signatures stable even if domain types evolve. `events.rs` implements the bridge: a task that subscribes to the domain event broadcast and forwards each event to the frontend through `app.emit`. The event names and payload shapes are defined as constants in this module so that the frontend's TypeScript types can be generated or checked against a single source.

---

### Composition Root (lib.rs)

**Crates.**

- `tauri` — for the builder and the run event handler.
- `tokio` — for the event channel construction and the shutdown task.

**Internal architecture.**

`lib.rs` is not a module in the sense of the others; it is the assembly point. It constructs the application state, creates the domain event broadcast channel, registers the command set exposed by the IPC module, spawns the event bridge during setup, and installs the exit handler that prevents termination until the project module has flushed pending writes with a timeout. It imports only the IPC module and the application state type; it does not import `git2`, `notify`, `blake3`, or any other domain crate directly.