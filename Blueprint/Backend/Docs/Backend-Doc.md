# MosaicPlus Backend Documentation

## 1. Scope

This document describes the backend currently implemented in `src-tauri/src`. The backend is a Rust library integrated with Tauri: the React interface calls IPC commands, while Rust keeps project state in memory, persists changes to disk, watches for external changes, performs Git operations, and generates exports.

The code is the source of truth. [Module Architecture](../Module%20Architecture.md) and [Module Internal Architecture](../Module%20Internal%20Architecture.md) provide useful context, but they also include proposed decisions that do not match the current code. Important differences are documented at the end.

## 2. Overview

The backend is organized into acyclic modules by responsibility:

```mermaid
flowchart TD
  Main[main.rs] --> Lib[lib.rs: Tauri composition]
  Lib --> IPC[ipc: commands and events]
  IPC --> Project[project: lifecycle and orchestration]
  IPC --> Export[export: file generation]
  Project --> Store[store: in-memory project state]
  Project --> Persist[persist: queue and worker]
  Project --> FS[fs: filesystem and watcher]
  Project --> Git[git: Git operations]
  Store --> Canvas[canvas: format and semantics]
  Store --> FS
  Store --> Paths[paths: relative paths and entries]
  Store --> Persist
  Persist --> FS
  Git --> Canvas
  Export --> Store
  Export --> Canvas
  Export --> FS
  FS --> Paths
  Canvas --> Paths
  Error[error] -. shared errors .-> IPC
  Error -.-> Project
  Error -.-> Store
```

The `store` is the data source queried by the frontend for file contents, the project tree, and canvas metadata. Writes first update in-memory state and are then queued for asynchronous persistence. Git operates on the on-disk working tree, so composite operations such as commits flush the queue before invoking Git.

Tauri-specific code is concentrated in `lib.rs` and `modules/ipc`. Domain modules do not directly depend on the Tauri runtime.

## 3. Entry Point, Configuration, and Dependencies

### `src/main.rs`

This is the binary entry point. Windows release builds disable the console window, then call `mosaicplus_lib::run()`. It contains no domain logic.

### `src/lib.rs`

It exports `modules` and, with the `tauri-app` feature, defines `run()`:

1. Creates a `tokio::sync::broadcast` channel with a capacity of 256 for domain events.
2. Creates `AppState` and manages it through Tauri.
3. Registers the IPC commands.
4. Registers the Tauri FS and Dialog plugins.
5. Starts the task that converts domain events to Tauri events during `setup`.
6. On shutdown, intercepts `ExitRequested`, takes the project out of app state, and attempts to close it in an asynchronous task with a five-second timeout before exiting the app.

### Features and crates

The crate uses Rust 2021 and declares Rust 1.85 as its minimum version. `tauri-app` is the default feature; it enables `tauri` and `tauri-plugin-opener`. The IPC module is also gated by this feature. `tauri-plugin-dialog` and `tauri-plugin-fs` are non-optional dependencies and are registered on the `Builder`.

| Dependency | Main use |
|---|---|
| `serde`, `serde_json` | DTOs, metadata, events, configuration, and error serialization. |
| `thiserror` | Typed error definitions. |
| `blake3` | Content hashing and detecting disk/memory drift. |
| `dashmap` | Concurrent file and canvas maps in the store. |
| `tokio` | Channels, tasks, timers, flushes, and asynchronous operations. |
| `notify`, `notify-debouncer-full` | Debounced filesystem change notifications. |
| `walkdir`, `ignore` | Recursive scanning and root `.gitignore` support. |
| `tempfile` | Atomic writes in the destination directory. |
| `git2` | Git implementation through libgit2. |
| `docx-rs` | DOCX file generation. |
| Tauri and plugins | Desktop shell, IPC, and native plugins. |

The current `Cargo.toml` has no `keyring` or `serde_evolve` dependency.

## 4. Modules and Responsibilities

### 4.1 `error`

Files: `modules/error/{mod.rs,types.rs,serialize.rs}`.

Defines `MosaicError`, `MosaicResult<T>`, and `ConflictKind`. Variants cover I/O, invalid paths, invalid canvas metadata, Git, conflicts, non-project directories, required authentication, export, and internal errors. Helpers such as `io_from`, `git`, and `internal` convert infrastructure failures into the shared error type.

`serialize.rs` implements a stable IPC representation with the shape `{ code, message, details }`. Codes include `IO`, `INVALID_PATH`, `INVALID_METADATA`, `GIT`, `CONFLICT`, `NOT_A_PROJECT`, `AUTH_REQUIRED`, `EXPORT`, and `INTERNAL`. The `message` comes from the textual representation of `MosaicError`; `details` contains relevant structured context such as a path, operation, or conflict kind.

The module performs no I/O and does not depend on Tauri.

### 4.2 `paths`

Files: `modules/paths/{mod.rs,project_path.rs,dir_entry.rs}`.

`ProjectPath` wraps a normalized relative path. `ProjectPath::new` rejects empty or absolute paths, `..` segments, root/prefix components, NUL bytes, and non-UTF-8 paths; `.` components are discarded. The type provides the filename, extension, parent folder, component-wise prefix comparison, and resolution relative to a root.

`is_canvas_metadata()` identifies files with a `.json` extension. `to_canvas_folder()` only maps the `<folder>/<folder>.json` pattern to a canvas folder.

`DirEntry` and `EntryKind` represent a tree entry (`File` or `Dir`), its relative path, size, and modification time.

**Security limitation:** validation and containment in `resolve()` are lexical; the function does not canonicalize symlinks. The abstraction prevents textual traversal but does not validate against symlink escapes.

### 4.3 `fs`

Files: `modules/fs/{mod.rs,atomic.rs,read.rs,tree.rs,watch.rs}`.

**`atomic.rs`** provides `write_atomic`, `hash_file`, `hash_bytes`, and internal rename, removal, directory-creation, and file-type checks. A write creates a `NamedTempFile` in the parent directory, writes and syncs the contents, persists the temporary file to the destination, and on Unix syncs the parent directory. It does not automatically create missing parent directories.

**`read.rs`** implements size-limited reads and returns a `ReadResult` containing content, a classified encoding (`Utf8`, `LossyUtf8`, or `Binary`), a BLAKE3 hash, size, and modification time. Binary classification uses the proportion of non-printable bytes; it is not a general detector for all file formats or encodings. Project loading and reconciliation use a 16 MiB limit.

**`tree.rs`** implements `scan_tree`. It traverses without following symlinks, sorts results by path, excludes `.git` and temporary files whose names start or end in `.tmp`, and can limit depth. With `respect_gitignore`, it applies the project's root `.gitignore`; it does not combine nested `.gitignore` files.

**`watch.rs`** implements `WatcherHandle` and `FsEvent` (`Modified`, `Created`, `Removed`, `Renamed`, `Bulk`). It uses `notify-debouncer-full` with a 400 ms debounce on a dedicated thread. It ignores paths outside the root, `.git`, and atomic temporary files. More than one translated event in a batch, or a watcher error, is converted to `Bulk`. `stop()` and `Drop` signal and join the thread.

### 4.4 `canvas`

Files: `modules/canvas/{mod.rs,schema.rs,migrate.rs,validate.rs,diff.rs}`.

Defines `CanvasMeta`, `PieceLayout`, `Connection`, `ViewState`, `CanvasDiff`, and `PieceMove`. The current version is `CURRENT_SCHEMA_VERSION = 1`. Layouts contain position, size, and collapsed state; connections contain an ID, endpoints, and label; view state contains pan and zoom.

`CanvasMeta::from_json` delegates to migration, which treats a missing version as v0, fills defaults, and rejects future versions. The folder is supplied by the caller and replaces the folder field from JSON. `to_json` serializes using the current version.

`validate` accepts a path-existence predicate and requires finite coordinates and dimensions, existing piece references, and connections whose endpoints exist and whose labels are not empty.

`diff_canvases` compares added/removed pieces, `x/y` position changes, and added/removed connections. Changes to size, `collapsed`, view state, or connection ID are not represented in the semantic diff. Connections are compared by `(from, to, label)`.

The module does not access the disk; the store and Git provide its input data.

### 4.5 `store`

Files: `modules/store/{mod.rs,state.rs,files.rs,conflict.rs,events.rs}`.

`ProjectState` maintains:

- Files (`DashMap<ProjectPath, FileEntry>`) with in-memory content, on-disk hash, current content hash, encoding, modification time, and dirty state.
- Canvases (`DashMap<ProjectPath, CanvasMeta>`).
- A flat tree protected by `RwLock`.
- A persistence queue sender and an event broadcast sender.
- Atomic counters for dirty, in-flight, and uncommitted changes.

Reads (`read_file`, `list_dir`, `tree`, `get_canvas`) use memory. `write_file` updates the in-memory content/hash/state, updates the tree, emits `DirtyChanged`, and attempts to enqueue a write. `create_file` creates empty content through the same flow. `rename` and `delete` update the in-memory view and enqueue filesystem operations. `save_canvas` validates and serializes metadata, updates the canvas map, and writes the JSON through the file queue. `populate` initializes clean entries and attempts to load recognized canvas JSON.

Queue submission uses `try_send`: if the queue cannot accept a command, the operation returns an error, although some in-memory mutations may already have happened.

`on_persist_completed` updates the on-disk hash only if the written snapshot is still current, clears dirty state, and emits `FileSaved` and `DirtyChanged`. Persistence errors leave the in-memory snapshot dirty.

`on_fs_event` processes simple events and routes directory/rename events to `reconcile`. `reconcile` rescans the tree, compares hashes, populates new or clean changed files, removes clean deleted entries, and emits conflicts for dirty files that diverged. Dirty files deleted externally produce `DeletedExternally`; dirty files modified externally produce `DirtyVsExternal`.

`DirtySummary` exposes `pending_writes` and `in_flight`, but the `in_flight_counter` is not updated in the observed code paths; treat the in-flight field as non-informative in the current implementation. The Git orchestrator updates the uncommitted counter.

### 4.6 `persist`

Files: `modules/persist/{mod.rs,command.rs,worker.rs}`.

`PersistCommand` represents `Write`, `Rename`, `Delete`, and a `Flush` variant with a one-shot acknowledgement. `PersistOptions::default()` enables drift checks before writes and allows two retries after failures.

`PersistWorker::spawn` starts a Tokio task. The task batches available commands, coalesces writes to the same path within a batch by retaining the latest snapshot, and preserves ordering around rename/delete operations. Before overwriting an existing file, it can compare the on-disk hash with the expected baseline; it also accepts a hash the worker itself wrote previously. On external drift, it notifies the callback and returns a conflict on the next flush. Writes use `fs::write_atomic`; success and errors are reported through the `PersistCallback` trait.

`PersistWorker::flush()` uses an internal control channel (`WorkerControl::Flush`), waits for the worker to drain preceding commands, and returns the first accumulated error. `shutdown()` performs a terminal flush and waits for the task. Although `PersistCommand::Flush` exists, the normal API flush flow uses the internal control channel.

Coalescing covers commands drained in each batch, not the entire future queue. The worker does not know about the store, project, or Git.

### 4.7 `git`

Files: `modules/git/{mod.rs,backend.rs,git2_impl.rs,status_cache.rs,diff.rs}`.

`GitBackend` defines a replaceable interface for opening/initializing a repository, status, commits, paginated logs, diffs, file history, blame, parallel checkout, restore, clone, push, and pull. The current implementation is `Git2Backend`, which stores a `git2::Repository` in `Mutex<Option<Repository>>`.

Serializable types include `Author`, `CommitId`, `CommitInfo`, `GitStatus`, `DiffResult`, `FileDiff`, `BlameLine`, `LineRange`, `PushReport`, and `PullReport`. Status separates branch, modified, added, deleted, and untracked paths.

**Notable behavior in `git2_impl.rs`:**

- `open_or_init` tries to open a repository and initializes one at the root if opening fails.
- `status` includes untracked files and classifies index/working-tree flags.
- `commit` adds and updates `*` in the index, then commits the complete set of changes; it does not accept a file selection. If the resulting tree is identical to the parent, it returns the parent commit without creating a new one.
- `log` walks HEAD by time and topology with a limit and offset; it returns an empty list when there is no HEAD.
- `file_history` walks commits and includes commits whose trees contain the path.
- `blame` retrieves line authorship from the content in HEAD.
- `restore` performs a hard reset and forced checkout of the commit.
- `push` sends the current branch and estimates the number of pushed commits using the local tracking reference.
- `pull` fetches and analyzes the remote; a fast-forward updates the branch and checks out the result. For divergence, it attempts a merge, returns conflicting paths and cleans up merge state if the index has conflicts; otherwise it creates a merge commit.
- `checkout_parallel` creates a branch/worktree for a commit. The current code calls `repo.worktree` twice in succession with the same name and destination; the second call may fail after the worktree has already been created.

`GitAuth` supports `SshAgent`, `SshKey`, `Token`, and `None`; `CredentialsProvider` is an interface for resolving credentials. However, `ProjectHandle` constructs `Git2Backend::new()` without a provider, and remote IPC commands pass `GitAuth::None`. There is currently no keychain integration.

`git/diff.rs` diffs trees between two commits and produces a textual patch per file. For `.json` paths matching `<folder>/<folder>.json`, it attempts to read metadata from both commits and attach a `CanvasDiff`; parse/read failures simply omit the semantic diff.

`StatusCache` is a `Mutex<Option<GitStatus>>` with `get`, `invalidate`, and `refresh`. It has no timer or task of its own; the project decides when to update it. Local or external changes do not always invalidate the cache, as described in the limitations section.

### 4.8 `project`

Files: `modules/project/{mod.rs,lifecycle.rs,orchestrator.rs,recent.rs}`.

`ProjectHandle` is the active-project facade. Through `ProjectInner` it owns the root, state, Git backend, status cache, event channel, persistence worker, watcher, shutdown signal, and background tasks.

**Opening (`ProjectHandle::open`):** verifies that the root is a directory; scans the tree while respecting `.gitignore`; loads `.md` files and JSON files recognized as canvas metadata into memory, up to 16 MiB, skipping binary files; opens or initializes Git; then creates the worker, store-update callback, watcher, and background tasks.

**Creating (`ProjectHandle::create`):** creates the root, requires it to be empty according to a scan that ignores no files, then initializes the state and Git repository as an empty project.

**Background tasks:** the watcher forwards events to `ProjectState`; `Bulk` triggers reconciliation. Reconciliation also runs every 30 seconds. The status task runs every 10 seconds and only populates the cache when it is empty.

**Composite operations:** `commit`, `restore`, `push`, and `pull` flush before Git operations. Commit resets the uncommitted counter; restore and pull reconcile memory with disk; pull adds conflicts found during reconciliation to the Git report. `status` uses the cache or refreshes it and updates the uncommitted counter.

**Closing:** `ProjectInner::close` flushes, stops the watcher, signals shutdown, waits for background tasks, then shuts down the worker. The flush result is propagated; the shutdown result is also propagated if the initial flush did not fail.

`RecentProjects` stores a list ordered by most recent open time in `recent-projects.json`, under `XDG_CONFIG_HOME/mosaicplus`, `$HOME/.config/mosaicplus`, or `./mosaicplus` as a fallback. The file is read with a 1 MiB limit and saved atomically.

### 4.9 `export`

Files: `modules/export/{mod.rs,order.rs,markdown.rs,docx.rs}`.

`ExportOptions` defines the source, format, TOC/numbering flags, and absolute output path. `export()` resolves the order, reads documents from the store, renders Markdown or DOCX, writes the result with `write_atomic`, and returns an `ExportReport` with document count, byte count, and warnings.

`resolve_order` accepts an explicit order or a folder. With an explicit order, missing paths produce `MissingDocument`. For a folder source, it uses canvas pieces and connections; it attempts a topological ordering only when the graph is connected and acyclic and every node is reachable from its roots. Otherwise, it uses lexical order. If there is no canvas or no valid pieces, it returns `EmptyCanvas`. Pieces referencing missing files are filtered before ordering and do not produce a warning in this path.

`markdown.rs` concatenates Markdown source with separators, can generate a simple TOC based on the first `# ` heading (or filename), and can number level-one headings as chapters. It is not a full Markdown parser.

`docx.rs` generates DOCX with `docx-rs`, applies Heading 1–3 styles, and can add a textual Contents list. The list is not a dynamic Word table of contents.

The exporter reads from the store; it does not commit or modify project documents, but it does write the requested output file.

### 4.10 `ipc`

Files: `modules/ipc/{mod.rs,state.rs,dto.rs,events.rs,commands/}`. The module is compiled only with `tauri-app`.

`AppState` holds one active project in `Mutex<Option<ProjectHandle>>`, the event sender, and recent projects. `require_project()` returns `NotAProject` when no project is open. `config_dir()` resolves the user's configuration directory.

`dto.rs` defines the external API shape. `DirEntryDto` converts paths to strings and `SystemTime` to `modified_ms` since the Unix epoch. `ProjectInfo` contains the root, name, branch, tree, and dirty summary. `ExportOptionsDto` validates paths from the request and converts them into domain types.

`commands/` registers **27 commands**:

| Group | Commands |
|---|---|
| Project | `project_open`, `project_create`, `project_close`, `project_flush`, `project_dirty_summary` |
| Files/tree | `file_read`, `file_write`, `file_create`, `file_rename`, `file_delete`, `file_list`, `project_tree` |
| Canvas | `canvas_load`, `canvas_save` |
| Git | `git_status`, `git_commit`, `git_log`, `git_diff`, `git_file_history`, `git_blame`, `git_checkout_parallel`, `git_restore`, `git_clone`, `git_push`, `git_pull` |
| Export | `export_markdown`, `export_docx` |

Handlers are thin adapters: they obtain `AppState`, require a project when needed, validate `ProjectPath`, and delegate. `project_open/create` close the previous project, initialize the new one, update recent projects, and register it in app state. Remote Git handlers use `GitAuth::None`. The `git_clone` handler also requires an active project before calling clone, even though cloning could semantically start without an open project.

`events.rs` maps `DomainEvent` to these stable channels:

| Domain event | Tauri channel |
|---|---|
| `FileSaved` | `file:saved` |
| `ExternalChange` | `file:external-change` |
| `Conflict` | `file:conflict` |
| `DirtyChanged` | `project:dirty-changed` |
| `UncommittedChanged` | `project:uncommitted-changed` |
| `TreeChanged` | `project:tree-changed` |

The task receives events from the broadcast channel and calls `app.emit(channel, &event)`. If `recv()` returns an error, including `Lagged`, the `while let Ok` loop exits; it does not recover or resubscribe automatically.

## 5. End-to-End Flows

### 5.1 File write

1. The `file_write` command validates the path and calls `ProjectState::write_file`.
2. The store updates content, hash, dirty state, and tree in memory, then emits `DirtyChanged`.
3. The store attempts to enqueue `PersistCommand::Write` on the bounded channel with capacity 256.
4. The worker batches received commands, keeps the latest write for a path within that batch, and checks for disk drift.
5. `fs::write_atomic` writes the snapshot.
6. The callback calls `on_persist_completed`, which confirms the hash, clears dirty state, and emits `FileSaved`/`DirtyChanged`.
7. The IPC bridge publishes Tauri events to the frontend.

### 5.2 External change

1. The watcher emits an event after debouncing, or periodic reconciliation detects a difference.
2. The project forwards the event to the store; renames, directories, multiple events, and watcher errors may trigger a full reconciliation.
3. The store compares the on-disk hash with `on_disk_hash` and checks dirty state.
4. A clean file is reloaded or removed and an external-change event is emitted; a divergent dirty file emits a conflict and its in-memory buffer is preserved.
5. `events.rs` maps the domain event to a Tauri channel.

### 5.3 Commit and synchronization

Commit flushes persistence before invoking `git2` on the working tree. The backend includes all tracked and untracked changes covered by `add_all/update_all`; the command does not support selecting files. Push and pull also flush first. Pull updates the worktree through fast-forward or merge, and `ProjectHandle::pull` reconciles the store afterward.

### 5.4 Shutdown

The Tauri exit handler prevents immediate exit, removes the project from app state, and calls `ProjectHandle::close` in a task with a five-second timeout. `close` drains writes, stops the watcher and project tasks, and shuts down the worker. The application then exits.

## 6. Contracts and Integration Rules

- Paths sent by the frontend are relative strings and should pass through `ProjectPath::new` before being used as project paths.
- File reads through IPC come from the in-memory store, not from a direct disk read on every request.
- Export fields inside `opts` use the Rust DTO's snake_case names; Tauri command arguments may map JavaScript camelCase to Rust snake_case.
- `DirEntryDto` times are milliseconds since the Unix epoch; Git timestamps are seconds.
- Events use stable channel names and serialized payloads with a `type` discriminator in snake_case.
- Commit/remote operations must account for Git reading from disk; flushing is part of consistency, not merely an optimization.
- Domain modules should return `MosaicResult` and should not expose `git2`, `notify`, or `std::io` errors directly through the IPC API.

## 7. Limitations and Differences from Older Notes

These observations describe the current code, not future proposals:

1. **Credentials:** `GitAuth` and `CredentialsProvider` exist, but the project constructs `Git2Backend::new()` without a provider; there is no keychain. Remote IPC passes `None`.
2. **Status cache:** the cache is invalidated only in flows that explicitly call `invalidate` (commit, restore, push, pull). A completed write or external event does not necessarily invalidate an already populated status cache.
3. **In-flight count:** `DirtySummary` has a field for it, but the corresponding counter is not incremented or decremented in the observed code.
4. **Queue and memory:** commands use `try_send`; enqueueing can fail after an in-memory mutation. Persistence coalescing happens per drained batch, not across the entire queue lifetime.
5. **Canvas:** the implemented migration is v0 to v1 through defaults; it does not use `serde_evolve`. Semantic diffs do not compare dimensions, collapsed state, or view state.
6. **Paths:** lexical validation does not resolve symlinks; `.json` is classified as possible metadata by extension, but a recognized canvas must match `<folder>/<folder>.json`.
7. **Clone and worktree:** `git_clone` requires an already open project; `checkout_parallel` attempts to create the same worktree twice.
8. **Watcher/events:** the watcher reduces multiple events in a batch to `Bulk`; the IPC event task exits on a broadcast error, including lag, and does not recover.
9. **Export:** folder-based export does not warn about missing document references after filtering them; disconnected/cyclic graphs fall back to lexical order. TOC and numbering are simple transformations, not full parsing.
10. **Shutdown:** the five-second timeout is logged, but the exit handler does not explicitly inspect a normal error returned by `close()`.
11. **Plugins:** `lib.rs` registers FS and Dialog. `tauri-plugin-opener` is optional in Cargo but is not registered on the builder in the current code.

The older notes also state that errors are converted into product-language messages, Git status is refreshed in the background after all relevant events, and the watcher applies broader temporary/ignore filtering rules. Read those claims with the qualifications in this section.

## 8. Rust File Layout

```text
src-tauri/src/
  main.rs
  lib.rs
  modules/
    mod.rs
    error/{mod.rs,types.rs,serialize.rs}
    paths/{mod.rs,project_path.rs,dir_entry.rs}
    fs/{mod.rs,atomic.rs,read.rs,tree.rs,watch.rs}
    canvas/{mod.rs,schema.rs,migrate.rs,validate.rs,diff.rs}
    store/{mod.rs,state.rs,files.rs,conflict.rs,events.rs}
    persist/{mod.rs,command.rs,worker.rs}
    git/{mod.rs,backend.rs,git2_impl.rs,status_cache.rs,diff.rs}
    project/{mod.rs,lifecycle.rs,orchestrator.rs,recent.rs}
    export/{mod.rs,order.rs,markdown.rs,docx.rs}
    ipc/{mod.rs,state.rs,dto.rs,events.rs,commands/}
```

`ipc` is gated by the `tauri-app` feature; the other domain modules can be used without starting the Tauri shell.
