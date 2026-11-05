# MosaicPlus backend

  

Rust backend crate for the MosaicPlus desktop application. The React/TypeScript frontend is intentionally not included. The Tauri command layer is exposed through `modules::ipc` and returns serializable DTOs or the common `MosaicError` contract.

  

## Layout

  

- `src/modules/error`: shared error model and stable IPC serialization.

- `src/modules/paths`: validated root-relative paths and directory entries.

- `src/modules/fs`: the only module that performs direct filesystem operations.

- `src/modules/canvas`: canvas schema, migration, validation and semantic diff.

- `src/modules/persist`: asynchronous write-behind worker.

- `src/modules/store`: in-memory project state and external-change reconciliation.

- `src/modules/git`: Git2 backend, semantic canvas diff integration and status cache.

- `src/modules/export`: Markdown and DOCX export.

- `src/modules/project`: project lifecycle and orchestration.

- `src/modules/ipc`: Tauri commands, DTOs, application state and event bridge.

  

## Frontend integration

  

Enable the default `tauri-app` feature and point `tauri.conf.json` `build.frontendDist` at the compiled React application. The command names registered for `invoke` are:

  

`project_open`, `project_create`, `project_close`, `project_flush`, `project_dirty_summary`, `file_read`, `file_write`, `file_create`, `file_rename`, `file_delete`, `file_list`, `project_tree`, `canvas_load`, `canvas_save`, `git_status`, `git_commit`, `git_log`, `git_diff`, `git_file_history`, `git_blame`, `git_checkout_parallel`, `git_restore`, `git_clone`, `git_push`, `git_pull`, `export_markdown`, `export_docx`.

  

`ExportOptionsDto.source` uses a tagged object:

  

```json

{ "type": "folder", "folder": "chapters" }

```

  

or

  

```json

{ "type": "explicit_order", "paths": ["chapters/one.md", "chapters/two.md"] }

```

  

The application state is managed once in `src/lib.rs`; `register_commands` only installs the invoke handler and does not create a second `AppState`.

  

## Persistence hash contract

  

The prompt uses `PersistCommand::Write.content_hash` for two incompatible meanings: the store task says it contains the new snapshot hash, while the persist task says it contains the previously loaded on-disk hash used for drift detection. The implementation keeps the drift-detection meaning so external edits are not silently overwritten: the store sends its current `on_disk_hash` in `content_hash`, and the worker computes the new snapshot hash after a successful atomic write before calling `on_saved`.

  

## Build

  

```sh

cargo check

cargo test

cargo clippy --all-targets --all-features

```

  

The Tauri build expects the existing frontend build output at the path configured in `tauri.conf.json`. On Linux, install the system packages required by Tauri/Wry and libgit2 before building the full desktop application.