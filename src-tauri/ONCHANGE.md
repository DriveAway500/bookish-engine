# MosaicPlus backend — decisions, deviations and limits

## 1. How to integrate

Copy into your existing `src-tauri/`:

| From this delivery | Action |
|---|---|
| `src/modules/`, `src/lib.rs`, `src/main.rs` | replace |
| `Cargo.toml` (deps + `[features]` + `[[test]]`) | merge — keep your `tauri`/plugin versions if they differ |
| `capabilities/default.json` | merge (`core:default`, `dialog:default`) |
| `tauri.conf.json` | **reference only** — merge the strict `security.csp`; icons/`frontendDist` are placeholders |
| `tests/` | copy |
| `../frontend-patch/*.ts` | replace the files in `src/backend/` (see §2) |

Only `tauri-plugin-dialog` is registered (folder picker). All file access goes through the backend; if the
frontend also uses `plugin-fs`/`plugin-opener`, register them in `lib.rs`.

## 2. The contract: the TypeScript bridge won

Where `Prompts.md` and the TS bridge disagree, the **TS bridge is the source of truth** (it is what the
frontend actually calls):

| Topic | Prompts.md | Implemented (TS bridge) |
|---|---|---|
| JSON field names | camelCase | **snake_case** (`modified_ms`, `pending_writes`, `schema_version`, `view_state`, …) |
| Event `type` tags | camelCase | **snake_case** (`file_saved`, `dirty_changed`, …) |
| `file_read` | returns `FileDto` | returns **`string`**; the flags are in the extra `file_snapshot` |
| `project_open` / `project_create` | `{name,path,branch}` | **`ProjectInfo` with `tree` and `dirty`** |
| Enum values | camelCase | `"File"`/`"Dir"`, `"Modified"`…, `"DirtyVsExternal"`… as in `types.ts` |
| `ExportWarning` | tuple variants | `{ kind, path }` objects (needed for the wire shape) |

`tests/contract.rs` reads `src/backend/types.ts`, `src/backend/commands.ts` and `src/lib/paths.ts` (no stale copies) and fails if a JSON key set, an enum value, an
error code, a command name or an **argument name** drifts. 

### Changes required in the frontend (`frontend-patch/`)
* `MosaicErrorCode`: + `NOT_FOUND`, `ALREADY_EXISTS`, `UNSUPPORTED`, `NO_PROJECT_OPEN` (`errors.ts` too —
  without it these arrive as plain `Error`, losing the code).
* New events: `file:save-failed` (`save_failed`) and `project:resync` (payload `null`; reload tree, dirty
  summary and open files — emitted when the event queue overflowed).
* `ExportOptions.ordering?` (`connections` default | `spatial` | `alphabetical`); two more warning kinds.
* Extra commands: `file_snapshot`, `file_resolve_conflict` (`"keep_mine" | "take_theirs"`), `dir_create`,
  `canvas_create`, `project_reconcile`, `project_recent_list`, `project_recent_remove`.

## 3. What was wrong in the previous backend, and what replaced it
(numbers = §7 of `Backend-Doc.md`)

| # | Problem | Now |
|---|---|---|
| 2 | Git status cache invalidated only by a few commands | refreshed (2 s debounce) after every completed write, every fs event and commit/restore/push/pull, plus a 10 s safety tick |
| 3 | `in_flight` never counted | `dirty` and `in_flight` are derived from entry **state transitions** in one place (`account()`), so they cannot drift |
| 4 | `try_send` could fail *after* the memory mutation; coalescing only per batch | a full queue marks the entry `needs_enqueue` and a 1 s resync re-sends it; rename/delete/create-dir that hit a full queue wait in an **ordered** deferred queue and block later writes behind them; the worker coalesces per path across the whole debounce window (`max_wait` bounds starvation) |
| 6 | symlink escapes | worker canonicalizes the deepest existing ancestor before every write/rename/delete; scans never follow symlinks; canvas metadata must be `<folder>/<folder>.json` |
| 7 | clone needed an open project; parallel checkout created the worktree twice | `git_clone` needs no project; `checkout_parallel` exports the tree into a sibling `"<name> (version <short id>)"` (no worktree) |
| 8 | burst → `Bulk`; event bridge died on lag | individual events up to 64 per batch, `Bulk` above; bridge emits `project:resync` on lag and keeps running |
| 9 | export hid missing pieces; cycles fell back to lexical order | `MissingDocument`/`SkippedNonMarkdown`/`EmptyCanvas`/`CycleBroken` warnings; topological order by connections with `(y, x, path)` ties; fence-aware numbering/TOC with GitHub-style slugs; DOCX built from a real Markdown parse |
| 10 | shutdown error ignored | `lib.rs` logs `close()` errors and the 5 s timeout, then exits |
| — | writes could lose or clobber data | write-behind worker: temp file + fsync + atomic rename, permissions kept; **drift check** (hash of disk vs. last known) so an external edit is never overwritten — it becomes a `Conflict` the author resolves; writes are ordered with rename/delete; deleting drops the pending write; `close`/`commit`/`restore`/`pull`/`checkout_parallel` flush first |
| — | memory vs. disk divergence | pure decision table (`decide`) applied to watcher events and to a periodic full `reconcile` that hashes only files whose size/mtime changed; `Conflicted` is reported once, not on every event |

## 4. Deviations from `Prompts.md` (deliberate)
* **No `ts-rs` bindings.** The hand-written bridge is the contract and uses snake_case; `tests/contract.rs`
  replaces generated bindings.
* **One event bridge per open project** (instead of one global `events_tx`); same behavior, simpler
  lifetime. `spawn_event_bridge(app, rx)` is exported.
* **`tracing-subscriber` not installed** (`lib.rs` may not import it); logs go nowhere until you add one.
* `RecentProjects` is `new(file)`/`list`/`touch`/`remove` (interior locking, atomic writes, corrupt file ⇒
  empty list) instead of `load/add/save`.
* `Project` (not `ProjectHandle`); `Project::status()` is `async`.
* Restore/pull re-sync memory with `invalidate_disk_stamps()` + `reconcile()` rather than
  populate/retain/set_tree — same result, and the frontend gets per-file `external_change` events.
* `FileEntrySnapshot.on_disk_hash` is `Option` (a never-saved file has none).
* Extra rule: a `Missing` file whose entry was never saved is *not* a conflict (it simply hasn't been written).
* Exceptions to "only `fs` touches the disk": `git/git2_impl.rs` (writes `.git/info/exclude` with
  `.mosaic-tmp-*`, empty-destination check, removing stale tracked files on restore) and
  `project/recent.rs` (reads its JSON). Enforced by `tests/architecture.rs`.

## 5. Behavior worth knowing
* Loaded into memory: the author's `*.md` files and the app's own files under `.mosaicplus/` (≤ 5 MiB; larger/binary/non-UTF-8
  files are listed and **read-only**). Other files appear in the tree only.
* `project_open` runs `git init` (branch `main`) if there is no repository. `project_create` requires a
  missing or **empty** folder.
* Opening another project flushes the previous one; if that flush fails the old project stays open.
* Renaming or deleting a folder renames or deletes its mirror under `.mosaicplus/canvases/` in the same operation; renaming a *piece* file
  does **not** edit the canvas (the frontend must save the canvas with the new path).
* Restore never moves HEAD: it snapshots the working tree (including untracked files) under
  `refs/mosaic/pre-restore/<unix-ts>`, then forces the tree to the commit; the author commits (or not).
* Pull refuses with uncommitted changes; a conflicting merge is **aborted** (repo left clean) and the
  conflicting paths are returned.
* Canvas semantic diff compares piece add/remove/move and connections `(from,to,label)`; not size,
  collapsed state or viewport.

## 6. Verified and not verified
Verified here (Linux, Rust 1.89): `cargo fmt --check`; `cargo clippy --all-targets -- -D warnings`; clippy with
`unwrap_used/expect_used/panic/indexing_slicing` on production code; `cargo check` with the Tauri feature;
**143 tests** — 130 unit (error, paths, fs incl. real watcher, canvas, persist worker, store state machine,
git against temp repos and a local bare remote, export, project integration), 4 architecture, 8 contract,
1 end-to-end author journey. Domain tests also run with `--no-default-features` (no Tauri/WebKit needed).

**Not verified:** launching the window / real IPC round-trip (no display in the sandbox — the command
signatures are checked against `commands.ts` by text, not by invoking Tauri); Windows/macOS (path and
watcher behavior is written to be portable but only Linux ran); remote git over HTTPS/SSH.

## 7. Known gaps
* **Remote auth:** `Git2Backend::with_credentials` accepts a `CredentialsProvider`, but `new_app_state`
  uses `Git2Backend::new()` (no keychain). Push/pull/clone work for local/file remotes and anything the
  system default credentials allow; HTTPS tokens or SSH keys need a provider wired in `ipc::new_app_state`.
* DOCX table of contents is a plain list (no page numbers/field); raw HTML in Markdown is dropped.
* `file_history` does not follow renames.
* `cargo test` doctests need `rustdoc` (none exist today).
* The crate keeps Tauri's `staticlib`/`cdylib`/`rlib` crate types (mobile template); a debug build of the
  static library is large (~1 GB) — trim `crate-type` if you only target desktop.

## 8. Project layout: everything the app writes lives in `.mosaicplus/`
```
<project>/.mosaicplus/book.json                       reading-order settings
<project>/.mosaicplus/canvases/.canvas.json           canvas of the project root
<project>/.mosaicplus/canvases/<folder>/.canvas.json  canvas of <folder> (mirrors the folder tree)
```
* The author's folders hold only the author's work. `paths::layout` is the single source of truth (the
  frontend mirrors it in `src/lib/paths.ts`; `tests/contract.rs` fails if they drift).
* The project root is a canvas like any other folder (`canvas_*` commands accept `""`).
* `ProjectState::tree()`/`list_dir()` never list `.mosaicplus/`; the files are still readable by path. Authors
  cannot create, move or delete anything inside it through the file commands.
* Hidden folders (`.name`) have no canvas, which is what keeps a mirror folder from colliding with `.canvas.json`.
* Not backward compatible by design (test versions): old `<folder>/<folder>.json` and `book.json` are ignored,
  and canvas schema v0 files are rejected instead of migrated.
* `.mosaicplus/` is meant to be committed: canvases are versioned with the text.


## Images, ignore flag and import (new)

- `assets` (pure, depends on `error`, `paths`): image kinds and signatures, GIF → static PNG (first frame),
  deterministic export names, and the Markdown image-reference scanner (`pulldown-cmark` offsets) used by
  export and import. Add the module to the allowed-dependency table in `tests/architecture.rs` when it is used
  from a new module.
- Images are ordinary files in the canvas folder and ordinary nodes of the reading-order graph. Export and
  reading order must treat `assets::is_image_path` files as nodes without text (they are not in `ProjectState`
  memory; export reads them from disk, after a flush).
- `PieceLayout.ignored` is applied in `export/order.rs` **before** nodes and edges exist; a new consumer of the
  canvas graph must go through `resolve_order`/`resolve_reading_flow` rather than read `pieces` itself.
- `PersistCommand::WriteNew` writes imported bytes in order with the structural commands and never overwrites.
- Imported Markdown keeps its text byte for byte except the destination of local image references, which point
  at the imported copy (counted in `ImportReport.rewritten_references`). Those images are added to the canvas as
  ignored items by the frontend so they are not placed twice.
- Known failing test that predates this work: `export::tests::markdown_joins_with_separator_and_normalizes_line_endings`
  (expects a `---` separator the code does not emit).


## Linearization (new algorithm)

- `export/linearize.rs` implements `Blueprint/Backend/Docs/Linearization-Spec.md`. It is pure (ids, weights, arrows in;
  node occurrences out) and replaces the former chain/insertion heuristics in `order.rs`. Only `resolve_graph` calls it.
- Positions (`y`, `x`) are not an input. They remain only in `ExportOrdering::Spatial`. Do not reintroduce them as a
  tie-break: determinism under id-preserving renames is a tested property.
- Costs are perturbed to `c·β^m + β^(m−i)` (section 5), which needs `~m·log2(m)` bits: `Fx` is a fixed-width two's-
  complement integer sized from the graph. Changing the flow code means re-running the brute-force and the
  residual-graph optimality tests in `linearize/tests.rs`.
- No arrow is sacrificed. The only `overridden` edges are cycle edges (`cycle_resolution`); `dominance_conflict` no
  longer exists. `Branch`/`Merge` warnings are declared but not emitted (a split or merge is normal now).

## Git Tree: comparison contract

The Git page compares two snapshots instead of walking commits. New commands (`git/compare.rs`):

| Command | Purpose |
|---|---|
| `git_refs` | HEAD (`unborn`, `detached`), branches, remote branches and tags for the reference selectors |
| `git_resolve_ref(spec)` | Validates one reference; also accepts the tokens `@empty`, `@index`, `@workdir` |
| `git_compare(request)` | Every changed path between `base` and `target`, plus the target snapshot so unchanged paths can be drawn |
| `git_compare_file(request, path)` | One file of that comparison with its patch text (binary content gets a note, not a patch) |

* `merge_base: true` is `A...B` (from the merge base); otherwise `A..B`. When a side is the index or the working
  tree, HEAD stands in for it when the merge base is computed.
* One primary status per path (`added`, `modified`, `deleted`, `renamed`, `type_changed`, `untracked`,
  `conflicted`, `ignored`). `no_net_change` marks a path that was staged and then reverted: libgit2 blends
  tree→index→workdir and reports it as modified with identical content on both ends, so `compare` filters those
  out of the net diff and re-adds them from the staged/unstaged areas.
* `staged` / `unstaged` are filled only when the base is HEAD (or the empty tree of a repository without
  commits) and the target is the index or the working tree, or for index → working tree. They are `null`
  otherwise, so the UI can hide them.
* `similarity` is **approximate**: `git2` does not expose the score libgit2 used for rename detection, so it is
  recomputed from shared lines (weighted by length).
* `fingerprint` changes with the content of either side (the working-tree side is hashed from disk); the
  "viewed" marks of the UI are keyed on it.
* A file replaced by a directory (or the reverse) is *not* a type change: Git reports a deletion plus additions,
  and the UI groups them.
* `compare.rs` reads link targets and hashes working-tree files, so it joins `git2_impl.rs` in the
  `tests/architecture.rs` list of modules allowed to touch the disk directly.
