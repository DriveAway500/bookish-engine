## Overview

The MosaicPlus backend is organized as a **modular, in-memory-first architecture**. The Rust layer maintains the project's working state in RAM as the source of truth for the frontend, while disk and Git operate as a persistence and versioning layer behind it. The frontend never pays the cost of disk I/O to read a file, list a directory, or load a canvas; it queries the backend, which answers from memory in constant time. Persistence to disk happens asynchronously through a dedicated worker, and Git operations are performed against the on-disk working tree only when the author explicitly requests them.

The architecture is divided into **ten modules**, each with a single, cohesive responsibility and a public API that is intentionally narrow. Modules are arranged in a strict dependency hierarchy: leaf modules (errors, paths) know nothing about the domain; domain modules (filesystem, canvas, store, persistence, Git) know their own concern and the layers directly beneath them; orchestration modules (project, export) compose multiple domains; and a single adapter module (IPC) is the only one that knows about Tauri. No module reaches upward, no module reaches sideways into a peer it should not know, and no domain module depends on Tauri.

The sections below describe each module: its purpose, the responsibility it owns, the responsibility it deliberately refuses, its public API surface, and its position in the dependency graph.

---

## The Module Graph

The dependency relationships between modules are unidirectional and acyclic. The error and paths modules sit at the bottom and are depended upon by everything. The filesystem and canvas modules sit above them and depend only on those two foundations. The store, persistence, and Git modules form the middle layer: store depends on filesystem and canvas; persistence depends on filesystem; Git depends on canvas. The project and export modules sit above the middle layer and orchestrate it. The IPC module sits at the top, is the only module aware of Tauri, and is imported by no other module.

The lib.rs file is the composition root. It is deliberately thin: it constructs the application state, registers the IPC commands, wires the domain event bridge, and configures a graceful shutdown path. It contains no business logic. Every behavior of the application lives inside a module, and lib.rs only assembles them.

---

## Module: error

**Purpose.** Provide a single, shared error type for the entire backend, with variants that map cleanly onto the failure modes the frontend must display to the author. The error type is serializable so that every Tauri command can return it directly, and its messages are written in the language of writers rather than the language of systems programmers.

**Responsibility.** Define the error enum, define the result alias used throughout the backend, and own the conversion between low-level error sources (I/O, Git, parsing) and the domain-level variants the frontend understands. The error type distinguishes between recoverable conditions the frontend can present as choices (conflicts, authentication requirements) and terminal conditions that must be reported as failures.

**Not responsible for.** It performs no I/O, knows no module, and does not format user-facing prose beyond a short canonical message. It does not depend on Tauri and does not know how errors are rendered in the UI.

**Public API.** The module exposes the error enum, its variants covering I/O, invalid paths, invalid metadata, Git failures, conflicts, non-project directories, authentication requirements, export failures, and internal errors. It exposes the result alias. It implements serialization for the error type so that IPC can transport it without translation, and it defines a stable, machine-readable error code alongside a human-readable message and an optional structured details payload.

**Dependencies.** None. This is a leaf module.

---

## Module: paths

**Purpose.** Make it structurally impossible for the frontend to read or write outside the project root, and eliminate the class of path-handling bugs that arise from relative paths, traversal sequences, and case sensitivity differences across operating systems.

**Responsibility.** Define the project path type: a newtype over an operating-system path that guarantees, at construction time, that the value is relative, normalized, and free of traversal segments that would escape the project root. Provide the resolution operation that joins a project path with the project root and re-validates the result. Provide the helpers the rest of the backend needs to reason about paths without re-implementing string manipulation: parent folder extraction, file name, extension, the predicate that identifies canvas metadata files, and the transformation from a metadata file to its owning canvas folder. Define the directory entry type used by the filesystem module and by the store when presenting the project tree.

**Not responsible for.** It does not touch the disk. It does not know what a canvas is beyond the naming convention that distinguishes metadata files. It does not know about Git, the store, or persistence.

**Public API.** The module exposes the project path type with its constructor, its resolution operation, its accessors, and its canvas-related predicates; the directory entry type with its path, kind, size, and modification time; and the entry kind enum. Every operation that could produce an invalid path returns the shared error type.

**Dependencies.** The error module only.

---

## Module: fs

**Purpose.** Own all direct interaction with the operating system's filesystem. This module is the only place in the backend where a file is opened, read, written, renamed, deleted, or watched. Everything above it speaks in terms of file contents and directory entries, never in terms of file descriptors or watchers.

**Responsibility.** Provide atomic writes: content is written to a temporary file in the same directory and then renamed into place, with the rename and the directory flushed to stable storage, so that a crash can never leave a partially written document. Provide reads with a configurable size limit and encoding detection, returning the decoded content, the detected encoding, the content hash, the size, and the modification time. Provide hashing of files and of in-memory byte slices, using a fast cryptographic hash that the store relies on to detect whether the on-disk content still matches what was loaded into memory. Provide directory scanning that respects the project's ignore rules and produces the flat list of directory entries the store uses to build its in-memory tree. Provide the filesystem watcher: a handle that, once started, observes the project root and delivers debounced filesystem events—modified, created, removed, renamed, and a coalesced bulk-change signal—to a channel. The watcher filters out the Git internal directory and the temporary files the atomic writer creates, so that the application's own writes do not echo back as external changes.

**Not responsible for.** It does not know what a project is, what a canvas is, what a dirty file is, or what Git is. It does not decide whether a filesystem event is caused by the application or by the user; it only reports that an event occurred. It does not maintain any in-memory state of file contents. It does not compare hashes to detect conflicts; it only computes them.

**Public API.** The module exposes atomic write, file hashing, byte hashing, bounded read with encoding detection and metadata, directory scanning, and the watcher handle with its start and stop operations. The watcher emits a filesystem event enum over a channel supplied by the caller. All operations return the shared result type, and all paths are operating-system paths validated by the paths module before being passed in.

**Dependencies.** The error module and the paths module.

---

## Module: canvas

**Purpose.** Own the schema, validation, migration, and semantic comparison of the canvas metadata file. The canvas metadata is the only structured artifact the application manages, and it is the artifact most likely to evolve over the product's lifetime; concentrating its evolution in one pure module keeps the rest of the backend insulated from schema changes.

**Responsibility.** Define the current canvas metadata schema: the folder it belongs to, the schema version, the layout of each piece, the set of connections with their labels, and the view state. Provide parsing that reads raw bytes, migrates older schema versions to the current one in memory, and validates the result against semantic rules: positions are finite numbers, connections reference pieces that exist, labels are non-empty, and referenced piece paths satisfy the canvas invariants. Provide serialization back to bytes at the current schema version. Provide semantic comparison between two canvas metadata values, producing a structured difference that lists added pieces, removed pieces, moved pieces with old and new positions, added connections, and removed connections. This structured difference is what the Git module uses to present a layout-aware diff, distinct from the textual diff of the underlying JSON.

**Not responsible for.** It performs no I/O and has no knowledge of the filesystem. It does not decide when migration is persisted to disk; it migrates in memory and returns the current-version value, and persistence is the responsibility of the module that calls it. It does not know about Git, the store, or the project lifecycle.

**Public API.** The module exposes the canvas metadata type with parsing, serialization, and validation operations; the validation entry point accepts a predicate that answers whether a given piece path currently exists, so that the canvas module can validate references without depending on the filesystem or the store. It exposes the semantic difference type and the comparison function. It exposes the schema version constant and the migration entry point.

**Dependencies.** The error module, the paths module, and the serialization libraries. Nothing else.

---

## Module: store

**Purpose.** Hold the in-memory project state that the frontend reads. This is the heart of the in-memory-first architecture: every file's current content, every canvas's current layout, and the project's directory tree live here, and the frontend's reads are answered from here.

**Responsibility.** Define the project state: a concurrent map from project paths to file entries, a concurrent map from canvas folders to canvas metadata, the directory tree, the counters that back the "saved" and "uncommitted" indicators, the sender for the persistence queue, and the broadcast sender for domain events. Define the file entry: the path, the current in-memory content, the hash of the content that is currently on disk, the dirty state, the last modification time, and the encoding. Provide the read operations that answer from memory: read a file, list a directory, load a canvas, obtain the project tree. Provide the write operations that mutate memory and enqueue persistence: write a file, create a file, rename, delete, save a canvas. Each write operation updates the in-memory state, marks the entry dirty, increments the dirty counter, emits a dirty-changed domain event, and enqueues a persistence command carrying the path and the content hash; it returns immediately without waiting for the disk. Provide the reaction to filesystem events: on a modification, compute the on-disk hash and compare it to the entry's recorded on-disk hash; if they match, the change was the application's own write and is ignored; if they differ and the entry is not dirty, update the in-memory content and emit an external-change event; if they differ and the entry is dirty, emit a conflict event. On removal, apply the analogous logic. Provide the reconciliation operation: a bounded pass over the project tree that detects drift between memory and disk that the watcher may have missed, and applies the same conflict rules. Provide the counters and summaries the frontend uses to display how many files are pending write and how many changes are unversioned. Define the domain event enum emitted to the rest of the application: file saved, external change, conflict, dirty count changed, uncommitted count changed, and tree changed.

**Not responsible for.** It does not touch the disk. When it needs a hash, it asks the filesystem module; when it needs to persist, it enqueues a command and returns; it never performs the write itself. It does not know about Git; the uncommitted counter is updated by the project module, which observes Git state and informs the store. It does not decide policy for conflict resolution; it reports the conflict to the frontend through a domain event and lets the author choose.

**Public API.** The module exposes the project state type with its read operations, its write operations, its reaction to filesystem events, its reconciliation operation, and its summary accessors. It exposes the file entry type. It exposes the domain event enum. It exposes the dirty state enum. The project state is constructed by the project module, which supplies the root, the persistence sender, and the domain event sender; the store never constructs itself and never owns a watcher or a Git handle.

**Dependencies.** The error module, the paths module, the filesystem module, the canvas module, and the persistence module's command type. It depends on the persistence module only for the command type it enqueues, not for the worker implementation.

---

## Module: persist

**Purpose.** Consume the persistence queue produced by the store and perform the actual writes to disk, decoupled from the frontend's request path so that typing and dragging never block on I/O.

**Responsibility.** Define the persistence command enum: write with a path, a content hash, and a snapshot of the content; rename with source and destination; delete with a path; and flush with a completion channel. Implement the worker: a background task that consumes commands from the queue, coalesces multiple pending writes to the same path so that only the most recent snapshot is written, performs atomic writes through the filesystem module, and invokes a completion callback after each successful write so that the store can update its record of the on-disk hash. The callback is how the loop closes: without it, the store would not know that its in-memory content is now also on disk, and the watcher would later report the application's own write as an external change. The worker also handles drift: before writing, it may verify that the on-disk content still matches the hash recorded at load time, and if it does not, it surfaces a conflict rather than overwriting an external edit. The flush command completes only when every pending write has been drained, which is what makes the "flush then commit" and "flush then exit" operations correct.

**Not responsible for.** It does not know what a canvas is, what a project is, or what Git is. It receives opaque bytes and paths. It does not maintain the in-memory state of the project; it only writes what the store hands it. It does not decide when to flush; it executes flushes on request.

**Public API.** The module exposes the persistence command enum, the worker type with its spawn operation that accepts the project root, the command receiver, the domain event sender, and the completion callback, and its flush and shutdown operations. The completion callback is a trait object provided by the project module; it is the seam that allows the store to be updated without the persistence module depending on the store.

**Dependencies.** The error module, the paths module, and the filesystem module.

---

## Module: git

**Purpose.** Isolate every interaction with Git behind a single trait, so that the rest of the backend never imports a Git library directly and so that the implementation can be swapped—from the mature libgit2 binding to the pure-Rust implementation—without touching a single caller.

**Responsibility.** Define the Git backend trait: open or initialize a repository, report status, commit with a message and an author, list the log with pagination, produce a diff between two commits, produce the history of a single file, produce blame for a range of lines, create a parallel checkout of an old version into a temporary location without disturbing the working tree, restore the working tree to an old version, clone from a remote, push to a remote, and pull from a remote. Provide the implementation of this trait using the chosen Git library. Provide status caching: because status is expensive in large projects, the module caches the most recent status and invalidates it on the events that can change it—a completed flush, a detected external change, a commit, a pull—and recomputes it in the background so that the frontend's status query is always answered from cache. Provide the diff entry point that, for canvas metadata files, delegates to the canvas module's semantic diff in addition to producing the textual diff, so that the frontend can present either view. Provide authentication handling: credentials are never stored in the project, are retrieved from the operating system's keychain, and are passed to remote operations through an explicit authentication value.

**Not responsible for.** It does not know about the in-memory store and does not read from it. It operates exclusively on the working tree on disk, which is why the commit operation requires a prior flush. It does not decide when to commit; it executes commits on request. It does not own the status cache's invalidation triggers; the project module notifies it of the events that should invalidate the cache.

**Public API.** The module exposes the Git backend trait, the commit information type, the status type, the diff result type, the blame line type, the authentication type, the push and pull report types, and the implementation's constructor. It exposes the status cache type with its query and invalidation operations. It exposes the diff entry point that augments textual diffs with canvas semantic diffs for metadata files.

**Dependencies.** The error module, the paths module, and the canvas module.

---

## Module: project

**Purpose.** Orchestrate the modules that hold state and perform I/O. This is the only module that composes the store, the persistence worker, the filesystem watcher, and the Git backend into a single running project, and the only module that implements operations that must cross those boundaries atomically.

**Responsibility.** Implement project lifecycle. Opening a project validates the root, scans the directory tree, reads every document and every canvas metadata file into the store, initializes or opens the Git repository, spawns the persistence worker with a completion callback that updates the store's on-disk hashes, starts the filesystem watcher and connects its event stream to the store's event reaction, and spawns the periodic reconciliation loop. Creating a project performs the same sequence for an empty root and initializes the repository. Closing a project flushes all pending writes, stops the watcher, shuts down the persistence worker, and releases the Git handle, all in an order that cannot lose data. Implement the composite operations. Commit is flush-then-commit: it drains the persistence queue, queries Git status, performs the commit, and updates the store's uncommitted counter. Parallel checkout flushes, performs the parallel checkout through the Git backend, and returns the temporary location. Restore flushes, performs the restore, and reloads the affected files into the store so that memory matches the new working tree. Pull flushes, performs the pull, and reconciles the store against the new working tree. Push flushes and performs the push. Implement the status refresh: whenever an operation can change Git status, the project module invalidates the Git status cache and updates the store's uncommitted counter. Implement the shutdown sequence that the application's exit handler invokes: flush with a timeout, and report failure if any write could not complete.

**Not responsible for.** It does not implement any of the operations it composes; it sequences them. It does not know Tauri. It does not format events for the frontend; it emits domain events through the store's event channel and lets the IPC module translate them.

**Public API.** The module exposes the project handle type, which owns the shared project state, the Git backend, the persistence worker, the watcher, and the shutdown token, together with the lifecycle operations to open, create, and close a project and the composite operations to commit, checkout in parallel, restore, push, and pull, plus the explicit flush operation and the status query that consults the Git cache. It exposes the recent projects type and its persistence, which lives outside any project.

**Dependencies.** Every domain module: the store, the persistence worker, the filesystem watcher, the Git backend, the canvas module for metadata validation during load, the paths module, and the error module. It does not depend on the IPC module.

---

## Module: export

**Purpose.** Close the loop between the assembled project and a distributable book, without imposing an export workflow on authors who never want one.

**Responsibility.** Resolve the order in which documents are concatenated, either from an explicit order supplied by the caller or from the canvas layout, and define that resolution as a distinct, testable operation. Generate Markdown: concatenate the resolved documents, optionally emit a table of contents, and optionally number chapters. Generate DOCX through a document-generation library. Write the output atomically through the filesystem module. Report what was exported: the number of documents, the total size, and any warnings, such as documents referenced by the order that no longer exist.

**Not responsible for.** It is strictly read-only with respect to the project. It does not modify any project file and does not perform any Git operation. It does not decide the order policy; it accepts the order as input and resolves it. It does not render to the frontend; it produces a file.

**Public API.** The module exposes the export options type, covering the source folder, the order specification, the output format, and the table-of-contents and chapter-numbering flags; the export operation that accepts the project state, the options, and a destination path and returns an export report; and the order resolution operation as a separately testable function.

**Dependencies.** The store for reading document contents, the canvas module for resolving canvas-based order, the filesystem module for the atomic write of the output, the paths module, and the error module.

---

## Module: ipc

**Purpose.** Be the single adapter between the Tauri runtime and the domain modules. This is the only module that imports Tauri, and it is the only module that no other module imports.

**Responsibility.** Define the Tauri commands, grouped by domain: project lifecycle commands, file commands, canvas commands, Git commands, and export commands. Each command is thin: it validates its input, resolves the current project from the application state, delegates to the appropriate domain module, and translates the shared error type into the command's return type. Define the data transfer objects for command requests and responses, serialized for the frontend. Implement the event bridge: a background task that subscribes to the domain event channel and forwards each event to the frontend under a stable event name with a stable payload shape. Register all commands with the Tauri builder.

**Not responsible for.** It contains no business logic. It does not touch the filesystem, the store, or Git directly; it only calls the project handle and the export module. It does not format error messages for display; the shared error type already carries a machine-readable code and a human-readable message.

**Public API.** The module exposes the command registration operation that the composition root invokes, and the event bridge spawner that the composition root invokes during setup. The individual commands are exposed only to the registration operation.

**Dependencies.** Every other module, and Tauri. It is the top of the graph and the only module with a Tauri dependency.

---

## The Composition Root

The lib.rs file is the composition root and nothing more. It constructs the application state, which holds the currently open project handle, the recent projects list, and the domain event sender. It builds the Tauri application, registers the command set exposed by the IPC module, spawns the event bridge during setup, and installs an exit handler that prevents the application from terminating until the project module has flushed pending writes, subject to a timeout, and then allows the exit. It contains no business logic, imports no domain library directly, and is the only place where the application state is instantiated and handed to Tauri.

---

## Cross-Cutting Principles

Three principles hold across every module. First, **no domain module knows Tauri**; Tauri awareness is confined to the IPC module and the composition root. Second, **no module reaches upward or sideways into a peer it does not own**; the dependency graph is a strict hierarchy, and the project module is the only place where multiple domains are composed. Third, **every module's public API is narrower than its implementation**: each module exposes the minimum surface its callers need, and the implementation details that would allow callers to bypass the module's guarantees—direct filesystem access from the store, direct Git access from IPC, direct schema manipulation from the frontend—are kept private by construction.

The result is a backend in which the in-memory-first model is not an optimization layered on top of a traditional design, but the organizing principle of the whole architecture: the store is the source of truth for reads, persistence is a background concern with an explicit completion signal, Git is an explicit, author-initiated operation performed only after the working tree has been brought up to date, and every module has exactly one reason to exist and one reason to change.