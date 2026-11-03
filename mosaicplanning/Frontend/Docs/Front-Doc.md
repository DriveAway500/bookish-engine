# MosaicPlus Frontend Documentation

## 1. Purpose and Scope

This document describes the frontend as it is implemented in this repository. It covers the React application, its state and component boundaries, user workflows, persistence, Tauri integration, development commands, and known implementation limits.

The frontend is a desktop-oriented React application. It runs inside a Tauri WebView for normal desktop use, while Vite provides the development server and production asset bundle. Rust owns filesystem, Git, canvas metadata, and export operations; the frontend owns presentation, interaction state, editor buffers, and coordination of user workflows.

This document describes shipped code, not every behavior proposed in [UI Detail](../UI%20Detail.md). Where that design document describes a feature not present in the implementation, the current limitation is called out below.

## 2. Technology Stack

- React 18 and TypeScript for the UI and application logic.
- Vite 5 for development and asset bundling.
- Zustand for application state, with persistence and Redux DevTools middleware where useful.
- Tauri 2 JavaScript APIs for invoking Rust commands, listening to backend events, and accessing native plugins.
- Tailwind CSS plus CSS variables for styling and light/dark themes.
- Radix UI primitives for menus, dialogs, switches, and context menus.
- CodeMirror 6 for Markdown editing; `react-resizable-panels` for adjustable panes.
- `@dnd-kit` for sortable/reorderable UI, Lucide React for icons, Zod for persisted-data validation, and Sonner for transient notifications.

## 3. Source Map

| Path | Responsibility |
|---|---|
| `src/main.tsx` | Browser/WebView entry point; imports global CSS and renders the React app. |
| `src/app/` | Composition root: providers, backend event bridge, startup bootstrap, and persistent application layout. |
| `src/domains/book/` | Reading order, assembled manuscript, preview controls, and export UI. |
| `src/domains/structure/` | Project folder tree and interactive canvas, including pieces and connections. |
| `src/domains/versions/` | Git history, commit detail and diff, version creation, restore, and synchronization controls. |
| `src/shared/editor/` | Global Markdown editor and rendered preview. |
| `src/shared/layout/` | Shared navigation, top bar, tabs, dialogs, project/file pickers, conflict UI, and error banner. |
| `src/shared/search/` | Global search palette. |
| `src/shared/settings/` | Application settings dialog. |
| `src/shared/ui/` | Reusable visual primitives and Radix wrappers. |
| `src/hooks/` | Cross-store workflows and reusable interaction orchestration. |
| `src/state/` | Zustand stores, shared types, and project lifecycle coordination. |
| `src/backend/` | Typed frontend boundary to Tauri commands, events, DTOs, and normalized errors. |
| `src/platform/` | Native dialog and opener plugin wrappers. |
| `src/lib/` | General utilities for paths, Markdown rendering, diffs, time, words, and class names. |
| `src/index.css` | Global styles, theme tokens, font imports, and editor/canvas styling. |

## 4. Architecture and Import Boundaries

The application follows a layered dependency model. Lower-level layers do not depend on higher-level components; domain and shared UI code should use hooks and stores instead of calling the backend bridge directly.

```mermaid
flowchart TD
	Entry[main.tsx] --> App[app composition]
	App --> UI[domains and shared UI]
	UI --> Hooks[workflow hooks]
	UI --> State[Zustand stores]
	Hooks --> State
	State --> Backend[typed Tauri bridge]
	State --> Platform[native platform wrappers]
	State --> Lib[shared utilities]
	UI --> Lib
	Platform --> Tauri[Tauri plugins]
	Backend --> TauriAPI[Tauri core API]
	TauriAPI --> Rust[Rust commands and events]
```

The practical layer rules are:

1. `src/backend/` contains only the typed Tauri bridge and its contract types.
2. `src/state/` owns shared client state and may call `src/backend/`, `src/platform/`, and `src/lib/`.
3. `src/hooks/` coordinates stores and backend-facing workflows for components.
4. `src/domains/` and most of `src/shared/` render UI and use hooks/stores; they must not import `@/backend` or `@tauri-apps/*` directly.
5. `src/shared/ui/` contains low-level visual primitives and must not depend on domain components.
6. `src/app/` assembles the application and may import domains, shared UI, state, backend, and platform code.

These rules are encoded in `eslint.config.js` with `eslint-plugin-boundaries` and a restricted-import rule. Backend types are re-exported through `src/state/types.ts` for UI use.

## 5. Runtime Composition and Startup

The runtime composition is deliberately small:

1. `src/main.tsx` imports `src/index.css`, imports the state registry so lifecycle registrations are evaluated, then renders `<App />` into the HTML element with ID `root`.
2. `App` composes `Providers`, `EventsBridge`, and `Bootstrap`.
3. `Providers` applies the configured theme to the document root and mounts the Sonner toaster.
4. `EventsBridge` subscribes once to backend events and routes them into the relevant stores. It renders no UI.
5. `Bootstrap` attempts to reopen the last project path from persisted UI preferences. While that request is pending it shows a compact boot screen. On failure it clears the remembered path and displays the project picker with an error message. With no remembered project it proceeds to the picker.
6. When a project is open, `AppLayout` renders the persistent shell and selected domain. When there is no project, `ProjectPicker` offers open, create, and clone flows.

Opening a project also loads project data through the project store. Book configuration is loaded when project information changes. The Structure domain restores its previously selected folder after the project tree becomes available.

## 6. Persistent Application Layout

`AppLayout` keeps navigation and file editing independent from the selected domain:

- **Domain rail:** fixed 76 px navigation for Versions, Structure, and Book. The selected domain is stored in `uiConfigStore`.
- **Top bar:** project menu, global search, keyboard-shortcut reference, synchronization menu/status, author avatar, settings, and other project actions.
- **Tab strip:** tabs are global to the application, not owned by an individual domain.
- **Domain content:** one of `VersionsDomain`, `StructureDomain`, or `BookDomain` is selected by persisted UI configuration.
- **Global editor:** shown beside the selected domain when the editor is visible and an active tab exists. The divider can resize the editor. Focus mode allows the editor to occupy the content region by itself.

The domain's own panes use `react-resizable-panels`; `usePanelSizes` stores their layout percentages. The global editor width is stored in pixels and translated to a percentage based on the available width.

## 7. State Ownership and Persistence

| Store | Owns | Persistence and notable behavior |
|---|---|---|
| `projectStore` | Open project information, file tree, Git status, pending-write count, author, loading state. | Project data is backend-owned. Actions open/create/clone/close projects, refresh the tree/status, and perform file operations. Uncommitted count is derived from Git status. |
| `editorStore` | Tabs, per-tab buffers, last saved content, and save status. | In-memory only. Each current-project file is loaded on first open. Editable buffers autosave after 300 ms; save confirmation is driven by `file:saved`. Parallel-version tabs are read-only. |
| `structureStore` | Selected folder, canvas DTO, dirty/loading flags, selection, tool, and file excerpts. | Persists selected folder in local storage. Canvas layout and view state are saved through the backend per folder. Canvas changes debounce for 500 ms and use a single-flight flush. |
| `versionsStore` | Commit log, selection/comparison, diff, file history, stats, filters, and busy flags. | Backend/Git is authoritative. History is paged in batches of 50; the local `unpushed` value counts commits created in this app since a successful push and is not an authoritative remote-ahead count. |
| `bookStore` | Reading order, draft order, manuscript options, loaded document text, and export state. | Project-local `book.json`; writes are debounced by 400 ms and serialized. Document content is read from project files and updated from editor buffers. |
| `uiConfigStore` | Active domain, theme, editor visibility/size, pane layouts, author settings, last project path, piece colors, and connection styles. | Stored in local storage and validated with Zod while merging persisted state. |
| `conflictsStore` | Outstanding local-versus-external file conflicts and active conflict path. | In-memory; populated from backend events and resolved through the conflict UI. |
| `noticesStore` | Persistent inline error banner and error routing. | In-memory. Conflicts go to conflict handling; selected backend errors become banners; other errors become toasts. |

`state/lifecycle.ts` is a small callback registry that avoids circular imports between stores. Before project close, editor buffers, canvas metadata, and book configuration are flushed. After close, project-scoped stores are reset.

## 8. Backend and Platform Integration

### Typed command bridge

`src/backend/commands.ts` groups the Rust IPC surface into project, file, canvas, Git, and export APIs. `invokeBackend` in `src/backend/invoke.ts` wraps Tauri's `invoke` and normalizes serialized Rust errors into `MosaicBackendError`. Shared DTOs and event contracts live in `src/backend/types.ts`.

The bridge is the source of truth for frontend command names and argument shapes. Tauri maps JavaScript camelCase command arguments to Rust snake_case parameters. Nested export options retain the backend DTO's field names.

### Backend events

`src/backend/events.ts` exposes six event channels:

| Event | Frontend reaction |
|---|---|
| `file:saved` | Marks the matching editor buffer as persisted. |
| `file:external-change` | Reloads a clean open buffer or leaves a dirty buffer for conflict handling, then refreshes the tree. |
| `file:conflict` | Adds a conflict and displays a warning. |
| `project:dirty-changed` | Updates the pending/in-flight write count. |
| `project:uncommitted-changed` | Refreshes Git status and checks whether the visible commit log needs reloading. |
| `project:tree-changed` | Refreshes the project tree. |

The subscription belongs only in `EventsBridge`; components and stores consume resulting state rather than creating duplicate event listeners. Listener registration is asynchronous and cleaned up on unmount. In a plain browser preview the Tauri event API may be unavailable; the bridge catches subscription failure so the UI can still mount, but native backend operations will not work there.

### Native platform wrappers

`src/platform/dialog.ts` wraps native directory and save dialogs. `src/platform/opener.ts` wraps opening a path and revealing an item in the system file manager. Keeping these calls behind platform wrappers prevents direct plugin dependencies from spreading through UI components.

The Tauri host must include and register the corresponding Rust plugins and grant the required capability permissions. Frontend npm dependencies alone are not sufficient to make native plugin calls available.

## 9. Cross-Cutting Workflows

### Opening a file

Components use `useOpenFile`. It asks `editorStore` to open or activate a tab, makes the editor visible, and dispatches `mosaic:focus-editor` so CodeMirror can take focus. The editor store reads file content only when the tab is first created. Most file-opening surfaces follow this same behavior, including the folder tree, canvas pieces, book manuscript, and version details.

### Editing and saving

`EditorBody` uses CodeMirror 6. A buffer change updates the editor store and patches any already-loaded Structure excerpt and Book document. A 300 ms timer schedules the backend write. Save state moves through clean, pending, saving, and error; a successful `invoke` alone does not mark the UI clean. The backend `file:saved` event confirms persistence. Tab close, project close, and the window `beforeunload` event request flushes.

### External changes and conflicts

For a clean open buffer, an external modification reloads from disk; an external deletion closes the tab. A dirty buffer is not overwritten. Conflict events feed the conflict store and modal, where the user can keep the local content, keep disk content, or defer the decision.

### Closing a project

The project close workflow invokes registered pre-close callbacks, flushes the backend project writes, closes the backend project, invokes post-close resets, clears the remembered project path, and resets project state. The callback registry keeps stores independent rather than importing one another in a cycle.

### Creating a version

`useCommitFlow` derives changed-file rows from Git status and flushes editor buffers, canvas metadata, and backend writes before asking the versions store to create a commit. The backend commit API accepts a message and author, not a selected file list; therefore the changed-file checklist is informational and its selection controls are disabled. After a successful commit, the frontend reloads history and Git status.

## 10. Domain Features

### 10.1 Structure

`StructureDomain` combines `FolderTree` and `Canvas` in a resizable horizontal split.

**Folder tree**

- Displays the project tree and supports filtering, folder selection, file opening, and file/folder operations.
- File operations are coordinated through `useFileOps` so open tabs and canvas state can be updated with rename, move, and delete operations.
- Folders are inferred from the backend's tree entries. The backend does not expose a standalone directory-creation command; the frontend represents a new folder by creating a placeholder Markdown file inside it.

**Canvas**

- Displays the selected folder's Markdown files as movable/resizable pieces, with content excerpts rather than editable file text.
- Supports selection, drag/drop of files from the tree, pan/zoom, fit-to-view behavior, and a conditional mini-map.
- Connections between pieces have editable labels. Piece color and connection display style are UI preferences because the backend canvas DTO does not contain those fields.
- Missing direct-child Markdown files can receive virtual default layouts on load; those layouts become backend metadata when the canvas is edited and saved.
- Canvas geometry, connections, and view state are saved by folder. Piece color and connection style preferences are local UI configuration.

Text editing remains in the global editor; the canvas is a visual organization surface.

### 10.2 Versions

`VersionsDomain` combines a history list/tree, commit detail, a bottom action bar, and a create-version dialog.

- History loads in pages of 50. The UI virtualizes visible commit rows and prefetches selected summary statistics.
- Selecting a commit loads its diff; two selected commits can be compared. The UI also supports comparing a commit with the current project state.
- Commit detail presents text, canvas, and file-oriented information and can navigate to a file's history or open a historical checkout as a parallel, read-only view.
- The action bar provides version creation, commit-message/hash search, and send/receive operations.
- Restore and sync results are reported with notices; a pull that creates conflicts is surfaced to the user.

**Current history constraints:** the UI is a linear commit list, not a branch/merge graph. The backend DTO does not expose parent lists or ahead/behind counts, so the UI uses the next older log entry for the usual commit diff and tracks a local unpushed counter. There are no branch creation, merge, or rebase controls. Period and canvas-specific filters described in [UI Detail](../UI%20Detail.md) are not implemented.

### 10.3 Book

`BookDomain` combines a reading-order pane, a read-only manuscript, an action bar, and an export modal.

- Markdown files can be added from the project tree, removed from the book without deleting the project file, and reordered by drag-and-drop.
- The explicit Order Files mode edits a draft order and supports saving or cancelling that draft.
- The manuscript assembles loaded file contents in reading order. Its options include table of contents, chapter numbering, reading view, and origin labels. Selecting a manuscript section opens its source file in the global editor.
- The reading order and export options are stored in project-local `book.json`, validated with Zod. Missing or invalid configuration starts with an empty reading order; invalid JSON displays a warning.
- Export supports Markdown and DOCX through backend commands and requests a destination using the native save dialog. Export warnings are summarized in a toast.

The manuscript is a viewer; source text is edited in the global editor.

## 11. Search, Settings, Errors, and Shortcuts

### Global search

`SearchPalette` is focused with `Cmd/Ctrl+K`. It searches project file paths, already-loaded commit messages and short hashes, and two quick settings actions. Selecting a file opens it; selecting a commit switches to Versions and selects it. Search does not currently index manuscript excerpts or arbitrary settings fields, despite the broader search description in [UI Detail](../UI%20Detail.md).

### Settings and theme

The settings dialog manages author identity, advanced mode, and theme. Theme supports light, dark, and system preference. `Providers` applies the choice to the `dark` class on the document root and observes operating-system theme changes while system mode is selected.

### Error presentation

`useNoticesStore.report` is the central frontend error funnel. Conflict errors are sent to conflict handling; selected error codes (including I/O, invalid path, Git, export, and authentication errors) become an inline banner; remaining failures become toasts. Some components also use success/warning toasts for completed operations.

### Visible shortcuts

- `Cmd/Ctrl+K`: focus global search.
- Middle-click a tab: close the tab.
- Double-click an empty canvas area: create a piece/file.
- `Cmd/Ctrl+click` canvas pieces: multi-select.
- `Ctrl+wheel`: zoom the canvas.
- `Cmd/Ctrl+click` commits: compare versions.

The top-bar shortcut menu is the in-app reference for these interactions. Do not assume shortcuts described only in [UI Detail](../UI%20Detail.md) are implemented.

## 12. Styling and Component Conventions

- Global design tokens are CSS variables in `src/index.css`; Tailwind maps semantic names such as `bg`, `fg`, `accent`, `border`, and `canvas` to those variables.
- The light theme is the default. The dark theme overrides the same token set under `.dark`.
- Inter is the interface sans-serif, Lora is used for reading/editorial text, and JetBrains Mono is used for code-like details.
- Shared button, dialog, menu, switch, and miscellaneous primitives live in `src/shared/ui/`; prefer those wrappers for consistent behavior and styling.
- Use Lucide icons for action controls and provide accessible labels/titles for icon-only buttons. Existing components use semantic elements and ARIA attributes where the interaction benefits from them.
- Keep domain-specific state in the owning store and domain rendering in its domain folder. Put cross-store procedures in a hook rather than duplicating orchestration in components.
- Do not add direct Tauri imports to `domains/` or `shared/`; add a backend API method, platform wrapper, store action, or hook at the appropriate boundary.

## 13. Development and Build Commands

From the repository root:

```bash
npm install
npm run dev
npm run typecheck
npm run lint
npm run build
npm run tauri dev
```

- `npm run dev` starts Vite on port `1420`, the URL configured for the Tauri development WebView. `strictPort` is enabled, so a busy port is an explicit startup error rather than silently selecting a different port.
- `npm run typecheck` runs `tsc --noEmit`.
- `npm run lint` runs ESLint against `src`.
- `npm run build` runs the TypeScript check before `vite build`.
- `npm run tauri dev` starts the desktop shell and its configured frontend dev server.
- Tauri production builds run `npm run build` before packaging and use `../dist` as `frontendDist`, relative to `src-tauri`.

The Vite `@` alias points to `src`, and `tsconfig.json` declares the matching TypeScript path alias. Keep both definitions aligned when changing aliases.

For plain-browser previews, React can render, but native dialog, opener, invoke, and event capabilities require the Tauri runtime. A browser preview is not a substitute for validating desktop workflows.

## 14. Known Gaps and Integration Notes

- Native plugin calls require matching Rust dependencies, plugin registration, and Tauri capability permissions in the host application.
- The project clone action is presented in the initial picker, but the current Rust `git_clone` IPC handler requires an already-open project. As a result, cloning from the no-project state is not a complete working flow.
- The parallel checkout backend implementation currently contains a duplicate worktree creation call; this can make opening a parallel version report an error after creating the destination.
- Creating a folder is implemented through a placeholder file, not a first-class directory operation.
- The advanced create-version file checklist cannot select a subset because the backend commit API commits the repository's changes as a whole.
- Search coverage, history filtering, and branch visualization are narrower than the aspirational UI description.
- The global editor and canvas/book previews share in-memory content only for documents already loaded in their respective stores; do not assume every preview has eagerly loaded every project file.

These are behavior and integration caveats, not claims that the frontend cannot render. Consult [Bridge](../Bridge.md) for the IPC contract notes and [UI Detail](../UI%20Detail.md) for the product layout/design narrative; where either conflicts with the code described here, the implementation is authoritative.
