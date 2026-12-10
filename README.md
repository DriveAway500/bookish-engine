# MosaicPlus

**Languages:** [English](README.md) · [Português](README_PT.md) · [Español](README_ES.md) · [简体中文](README_ZH.md) · [日本語](README_JA.md) · [Русский](README_RU.md)

> [!WARNING]
> **MosaicPlus is under heavy development and is currently unstable.** It is not ready for production use, and data loss or incompatible project changes may occur. Use it only with test projects and backed-up copies of your work.

| MosaicPlus Structure | MosaicPlus Preview |
| --- | --- |
| ![MosaicPlus Structure domain](Blueprint/assets/structure_tab.png) | ![MosaicPlus Preview domain](Blueprint/assets/preview_tab.png) |

MosaicPlus is an offline-first desktop application for writing, organizing, and assembling books and other long-form documents.

The application uses a visual canvas to organize individual Markdown documents into a larger manuscript. Documents can be positioned freely, connected to represent relationships, and arranged into a reading order. This order determines how the documents are assembled into a single linear manuscript, which can then be edited as a whole and exported to Markdown or DOCX. The canvas therefore serves both as a visual workspace and as the structure used to produce the final document.

Projects are not restricted to a predefined hierarchy or document type. Chapters, scenes, character sheets, research notes, screenplays, and worldbuilding documents are all independent Markdown files that can be organized and assembled according to the project's needs.

Each project is stored locally as a folder containing Markdown files and metadata for canvas layout and project state. Git integration provides version history and allows changes to be tracked over time. The core writing and document assembly workflow works entirely offline, without requiring a cloud account or external service.

## What it does

- Lets you arrange Markdown pieces on a canvas and connect them with labeled arrows.
- Stores everything as `.md` files and folders, so the project stays readable outside the app.
- Uses real Git for versioning: commits, history, diffs, opening an old state side by side, and restoring earlier versions.
- Works offline. A Git remote is optional and only needed if you want backup or collaboration.
- Keeps your open tabs and editor in place when you switch between Structure, Versions and Book.
- Lets you set a reading order, preview the combined book, and export it as Markdown or DOCX.

## The three domains

### Structure

Browse the project file tree and place the files of a folder on a canvas. Pieces can be moved, resized, collapsed, colored and connected. Canvas metadata is stored in `.mosaicplus/canvases/`, mirrored alongside the project's folder structure.

### Versions

Create versions manually with a commit message, look through the commit graph and file diffs, filter history, open an older state in a separate folder, restore a previous state, and sync with a Git remote.

### Book

Build the manuscript from your project files, reorder the reading sequence, preview the rendered document and export it as Markdown or DOCX. Reading-order settings are stored in `.mosaicplus/book.json`.

## Project format

Projects are plain directories. For example:

```text
my-novel/
├── .mosaicplus/
│   ├── book.json
│   └── canvases/
│       ├── .canvas.json
│       ├── characters/
│       │   └── .canvas.json
│       └── chapters/
│           └── .canvas.json
├── characters/
│   └── anna.md
├── chapters/
│   ├── chapter-1.md
│   └── chapter-2.md
└── .git/
```

- Markdown files hold the author's writing.
- `.mosaicplus/canvases/` contains the JSON canvas data: piece positions, sizes, colors, connections and view state.
- `.mosaicplus/book.json` contains the reading-order settings.
- Git stores the full history in its standard format.
- `.mosaicplus/` is project metadata and is intended to be committed with the text.
- You can open the Markdown and JSON files in any other editor or Git client.

Saving and versioning are separate. Autosave writes work to disk, while a commit is only created when you choose **Create version**. If an external edit changes a file since it was loaded, MosaicPlus reports a conflict instead of silently overwriting the disk copy.

## Installation and development

MosaicPlus is a Tauri desktop app built with React/TypeScript and Rust.

### Requirements

- Node.js 18 or newer
- npm
- Rust 1.85 or newer
- Git
- The platform packages needed by Tauri/Wry and libgit2

On Linux, the exact Tauri system packages depend on your distribution. You need a desktop environment and the native webview libraries.

### Install and run

```bash
npm install
npm run tauri dev
```

The Vite dev server runs on port `1420`.

### Other commands

```bash
npm run dev          # Start the frontend dev server
npm run typecheck    # Type-check the frontend
npm run build        # Type-check and build the frontend
npm run preview      # Preview the frontend build
npm run tauri build  # Build the desktop app
```

Backend checks, run from the repository root:

```bash
cd src-tauri
cargo check
cargo test
cargo clippy --all-targets --all-features
```

A regular browser can render parts of the interface, but project operations need the Tauri shell and its registered backend commands and plugins.

## Architecture

```mermaid
flowchart TD
	author((Author))

	subgraph frontend["Frontend shell"]
		app["Desktop app<br/>src/app/App.tsx"]
		picker["Project picker<br/>src/hooks/useProjectPicker.ts"]
		bridge["Typed IPC bridge<br/>src/backend/commands.ts"]
		state["Zustand state<br/>src/state/"]
		hooks["Application hooks<br/>src/hooks/"]
	end

	subgraph writing["Writing domains"]
		structure["Structure canvas<br/>src/domains/structure/Canvas.tsx"]
		pieces["Canvas pieces<br/>src/domains/structure/Piece.tsx"]
		editor["Markdown editor<br/>src/shared/editor/EditorBody.tsx"]
		book["Book assembly<br/>src/domains/book/Manuscript.tsx"]
		reading["Reading order<br/>src/domains/book/ReadingOrder.tsx"]
		versions["Versions and diffs<br/>src/domains/versions/"]
	end

	subgraph project_services["Project data"]
		files["Markdown files and folders"]
		canvas_meta["Canvas metadata<br/>.mosaicplus/canvases/"]
		book_meta["Reading order<br/>.mosaicplus/book.json"]
		markdown["Markdown rendering<br/>src/lib/markdown.tsx"]
	end

	subgraph backend["Rust backend"]
		ipc["Tauri IPC<br/>modules/ipc/"]
		project["Project lifecycle<br/>modules/project/app.rs"]
		store["In-memory project store<br/>modules/store/"]
		persist["Async persistence<br/>modules/persist/worker.rs"]
		atomic["Atomic file writes<br/>modules/fs/atomic.rs"]
		canvas["Canvas schema and validation<br/>modules/canvas/"]
		git["Git operations<br/>modules/git/git2_impl.rs"]
		export["Markdown and DOCX export<br/>modules/export/"]
	end

	local_project["Local project folder"]
	remote[("Optional Git remote")]

	author --> app
	app -. opens projects .-> picker
	picker --> bridge
	author --> structure
	author --> editor
	author --> reading
	author --> versions
	structure --> pieces
	structure <--> state
	editor --> hooks
	reading --> book
	book --> markdown
	versions --> hooks
	hooks <--> state
	hooks --> bridge
	bridge --> ipc
	ipc --> project
	project --> store
	project --> git
	project --> export
	store --> persist
	persist --> atomic
	atomic --> local_project
	files --> local_project
	canvas_meta --> canvas
	canvas --> store
	book_meta --> local_project
	git --> local_project
	git -. syncs optionally .-> remote

	classDef frontend_node fill:#dbeafe,stroke:#2563eb,color:#172554
	classDef domain_node fill:#fef3c7,stroke:#d97706,color:#78350f
	classDef data_node fill:#dcfce7,stroke:#16a34a,color:#14532d
	classDef backend_node fill:#ffe4e6,stroke:#e11d48,color:#881337
	classDef actor_node fill:#e0e7ff,stroke:#4f46e5,color:#312e81
	class app,picker,bridge,state,hooks frontend_node
	class structure,pieces,editor,book,reading,versions domain_node
	class files,canvas_meta,book_meta,markdown data_node
	class ipc,project,store,persist,atomic,canvas,git,export backend_node
	class author,local_project,remote actor_node
```

### Frontend

- React 18 and TypeScript
- Vite
- Zustand for app state
- CodeMirror 6 for Markdown editing
- Tailwind CSS and Radix UI for the interface
- `dnd-kit` for ordering, drag and drop, and canvas interactions
- Tauri IPC for typed communication with the Rust backend

The frontend is split into layers, each only using the ones below it in this list:

```text
app/       Composition and app layout
backend/   Typed Tauri bridge
platform/  Tauri dialog and opener wrappers
state/     Zustand stores
hooks/     Glue between backend and stores
shared/    Reusable layout, editor, search, settings and UI components
domains/   Structure, Versions and Book features
lib/       Pure frontend helpers
```

Domain components never call Tauri directly. They go through hooks or stores, and only the app's event bridge subscribes to backend events.

### Backend

The Rust backend keeps project state in memory. The store is the source of truth for frontend reads, and a write worker saves changes to disk asynchronously using atomic writes and ordered persistence. Git operations run on the flushed working tree and only happen when the author asks for them.

```text
error       Shared error contract
paths       Path validation and project-relative paths
fs          Filesystem, atomic writes, watching and hashing
canvas      Canvas schema, migration, validation and semantic diff
store       In-memory project state
persist     Asynchronous disk persistence
git         Git repository operations and status cache
project     Project lifecycle and cross-module operations
export      Markdown and DOCX export
ipc         Tauri command and event adapter
```

The IPC commands cover the project lifecycle, file and folder operations, canvas metadata, Git history and sync, and export.

Canvas metadata uses the `.mosaicplus/canvases/` layout: hidden folders have no canvas, and project roots use `.mosaicplus/canvases/.canvas.json`. The former sibling `<folder>/<folder>.json` format is not supported.

## Testing

Rust architecture, IPC contract and end-to-end tests live in `src-tauri/tests/`.

```bash
cd src-tauri
cargo test
```

Frontend checks, run from the repository root:

```bash
npm run typecheck
npm run build
```

## Privacy and data ownership

MosaicPlus has no sync server of its own. Your data stays in local files, and you can back it up or share it through GitHub, GitLab or any other Git remote if you want.

There is no proprietary database. Canvas metadata is JSON, writing is Markdown and history is standard Git.

## License

MIT. See `LICENSE` for details.