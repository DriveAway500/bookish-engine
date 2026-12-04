# MosaicPlus

> [!WARNING]
> **MosaicPlus is under heavy development and is currently unstable.** It is not ready for production use, and data loss or incompatible project changes may occur. Use it only with test projects and backed-up copies of your work.

![MosaicPlus Structure domain](Blueprint/assets/structure_tab.png)

MosaicPlus is a desktop app for planning and assembling books. You write in Markdown, arrange your pieces on a canvas, keep history with Git, and export the finished manuscript to Markdown or DOCX. It works fully offline.

A project is just a folder of Markdown files plus some JSON that stores the canvas layout. MosaicPlus doesn't force chapter folders, document types or a specific workflow on you. Character sheets, scenes, chapters, notes, screenplays and worldbuilding are all plain Markdown files, and you organize them however you like.

## What it does

- Lets you arrange Markdown pieces on a canvas and connect them with labeled arrows.
- Stores everything as `.md` files and folders, so the project stays readable outside the app.
- Uses real Git for versioning: commits, history, diffs, opening an old state side by side, and restoring earlier versions.
- Works offline. A Git remote is optional and only needed if you want backup or collaboration.
- Keeps your open tabs and editor in place when you switch between Structure, Versions and Book.
- Lets you set a reading order, preview the combined book, and export it as Markdown or DOCX.

## The three domains

### Structure

Browse the project file tree and place the files of a folder on a canvas. Pieces can be moved, resized, collapsed, colored and connected. Positions and connections are saved in a single `<folder>.json` file next to the folder's Markdown pieces.

### Versions

Create versions manually with a commit message, look through the commit graph and file diffs, filter history, open an older state in a separate folder, restore a previous state, and sync with a Git remote.

### Book

Build the manuscript from your project files, reorder the reading sequence, preview the rendered document and export it as Markdown or DOCX.

## Project format

Projects are plain directories. For example:

```text
my-novel/
├── characters/
│   ├── anna.md
│   └── characters.json
├── chapters/
│   ├── chapter-1.md
│   ├── chapter-2.md
│   └── chapters.json
└── .git/
```

- Markdown files hold your writing.
- The JSON file in each folder holds the canvas data: piece positions, sizes, colors, connections and view state.
- Git stores the full history in its standard format.
- You can open the files in any other editor or Git client, even without MosaicPlus.

Saving and versioning are separate. Autosave writes your work to disk, and a commit is only created when you choose **Create version**.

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
npm run lint         # Lint the frontend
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

The Rust backend keeps project state in memory. The store is the source of truth for frontend reads, and a write worker saves changes to disk asynchronously. Git operations run on the flushed working tree and only happen when the author asks for them.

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

## Contributing

Pull requests are open. Before sending one:

1. Read the relevant technical docs under `Blueprint/`.
2. Keep Rust in charge of project state, graph ordering, persistence, Git and export.
3. Respect the frontend layering. Domain components must not import Tauri or the backend bridge directly.
4. Add or update Rust tests for backend changes, and TypeScript contract fixtures for IPC changes.
5. Run the frontend typecheck and lint, plus the relevant Rust tests.

### AI-assisted contributions

AI-generated contributions are welcome. The contributor submitting them is responsible for reviewing every change, testing it thoroughly and confirming that it does not break the application.

AI-assisted pull requests must:

- Follow the architecture, behavior and implementation specifications in `Blueprint/`.
- Preserve existing boundaries and data ownership rules.
- Include or update tests for the changed behavior when practical.
- Pass the relevant frontend checks and Rust tests described below before submission.

Do not submit unverified generated code or code that conflicts with the Blueprint specifications.

Some places where help would be useful:

- Canvas interaction and accessibility
- Git history and conflict handling
- Reading order and export behavior
- Markdown editor improvements
- Cross-platform builds and packaging
- End-to-end and contract tests
- Developer-only test fixtures and corpus tools

Developer-only Python tooling is described in `PYTHON_TOOLS.md`. Python is not part of the MosaicPlus runtime and shouldn't turn into a second implementation of project, Git, canvas or export logic.

## Testing

Rust architecture, IPC contract and end-to-end tests live in `src-tauri/tests/`.

```bash
cd src-tauri
cargo test
```

Frontend checks, run from the repository root:

```bash
npm run typecheck
npm run lint
npm run build
```

## Privacy and data ownership

MosaicPlus has no sync server of its own. Your data stays in local files, and you can back it up or share it through GitHub, GitLab or any other Git remote if you want.

There is no proprietary database. Canvas metadata is JSON, writing is Markdown and history is standard Git.

## License

MIT. See `LICENSE` for details.