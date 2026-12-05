# MosaicPlus backend

Rust crate of the MosaicPlus desktop application (Tauri 2). The React/TypeScript frontend lives in the same
repository and talks to it only through the typed bridge in `src/backend/`. The complete reference — architecture,
invariants, every module, the IPC contract, flows and on-disk formats — is in
[`Docs/Backend-Doc.md`](Docs/Backend-Doc.md); this page is the short version.

## Layout

| Module | Responsibility |
|---|---|
| `src/modules/error` | Shared error model and stable IPC serialization |
| `src/modules/paths` | Validated root-relative paths, directory entries and the `.mosaicplus/` layout |
| `src/modules/fs` | The only module that touches the disk |
| `src/modules/canvas` | Canvas schema, validation and semantic diff (pure) |
| `src/modules/persist` | Asynchronous write-behind worker |
| `src/modules/store` | In-memory project state and external-change reconciliation |
| `src/modules/git` | Git2 backend, canvas-aware diff and status cache |
| `src/modules/export` | Document ordering (reading flow), Markdown and DOCX export |
| `src/modules/project` | Project lifecycle and orchestration |
| `src/modules/ipc` | Tauri commands, DTOs, application state and event bridge |

## Where a project keeps its data

Everything the app writes lives in the hidden `.mosaicplus/` folder at the project root, and nothing else is added
to the author's folders:

```text
<project>/.mosaicplus/book.json                        Book settings
<project>/.mosaicplus/canvases/.canvas.json            canvas of the project root
<project>/.mosaicplus/canvases/<folder>/.canvas.json   canvas of <folder>
```

Commit `.mosaicplus/` together with the text so canvases are versioned. The folder is hidden from the author's tree
and cannot be changed through the file commands.

## Frontend integration

Enable the default `tauri-app` feature and point `tauri.conf.json` `build.frontendDist` at the compiled React
application. The 36 registered commands, their arguments and the events are listed in `Backend-Doc.md` §6 and
mirrored by `src/backend/commands.ts`. `ExportOptionsDto.source` is a tagged object:

```json
{ "type": "folder", "folder": "chapters" }
```

or

```json
{ "type": "explicit_order", "paths": ["chapters/one.md", "chapters/two.md"] }
```

`folder` may be `""` (the project root). The application state is created once in `src/lib.rs`;
`register_commands` only installs the invoke handler.

## Build and test

```sh
cargo test --no-default-features --lib      # domain code only, no WebKit needed
cargo test                                  # everything, including IPC and the contract tests
cargo clippy --all-targets -- -D warnings
```

The full desktop build needs the Tauri/Wry system packages and libgit2 on Linux (see `Backend-Doc.md` §2.1).
