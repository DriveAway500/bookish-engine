# MosaicPlus Frontend — Technical Documentation

> React 18 + TypeScript + Vite frontend for **MosaicPlus**, a Tauri desktop writing tool where authors assemble books as visual puzzles.

---

## Table of contents

1. [Overview](#1-overview)
2. [Getting started](#2-getting-started)
3. [Tech stack](#3-tech-stack)
4. [Project structure](#4-project-structure)
5. [Architecture and layer rules](#5-architecture-and-layer-rules)
6. [Application lifecycle](#6-application-lifecycle)
7. [State stores](#7-state-stores)
8. [Backend integration](#8-backend-integration)
9. [Hooks reference](#9-hooks-reference)
10. [UI layers and shared components](#10-ui-layers-and-shared-components)
11. [Domains](#11-domains)
12. [Cross-cutting behaviors](#12-cross-cutting-behaviors)
13. [Design system](#13-design-system)
14. [Persistence reference](#14-persistence-reference)
15. [Error handling](#15-error-handling)
16. [Known limitations and backend gaps](#16-known-limitations-and-backend-gaps)
17. [Extending the app](#17-extending-the-app)
18. [Testing and verification checklist](#18-testing-and-verification-checklist)
19. [Glossary](#19-glossary)

---

## 1. Overview

MosaicPlus organizes an author's work into **three domains**, always viewed through the same persistent chrome:

|Domain|Purpose|Main surface|
|---|---|---|
|**Structure**|Arrange the pieces (files) of a folder on a free-form canvas|Folder tree + canvas|
|**Versions**|Browse history, inspect diffs, create versions, sync|Commit tree + commit detail|
|**Book**|Define the reading order and preview/export the manuscript|Reading order + manuscript|

A **global editor** (CodeMirror 6, Markdown) opens beside whichever domain is active. Tabs and the editor are orthogonal to the domain: switching domains never closes a tab.

The frontend talks to the Rust backend exclusively through the typed bridge in `src/backend/` (not part of this documentation's scope and **never modified**). The frontend does not implement any backend behavior.

### Key design principles

- **One owner per piece of data.** Each datum lives in exactly one store; other stores read it with `getState()`.
- **Viewers are read-only.** Canvas, commit tree, diff and manuscript never allow inline text editing. Only the editor edits file content.
- **Autosave, manual commit.** File and canvas edits are saved automatically with debounce; versions (commits) are created only from the _Create version_ modal.
- **Strict layering.** UI components cannot reach the backend; an ESLint rule enforces it.

---

## 2. Getting started

### Requirements

- Node.js 20.19+ (or 22.12+) and npm — required by Vite 7
- A Tauri shell (Rust) that loads the Vite dev server and registers the commands/events used by `src/backend/`

### Scripts

```bash
npm install
npm run dev         # Vite dev server on http://localhost:1420 (strict port)
npm run typecheck   # tsc --noEmit
npm run build       # tsc --noEmit && vite build
npm run preview     # preview the production build
npm run tauri dev   # the full desktop app (needs the Rust toolchain and the Tauri system libraries)
```

The project ships no ESLint setup (see [§5.3](#53-enforcement)); `typecheck` and `build` are the frontend's gates, and the
Rust crate has its own test suite (`Backend-Doc.md` §11).

### Tauri plugins required

Outside the bridge the app uses two Tauri plugins, wrapped in `src/platform/`:

|Plugin|Used for|Wrapper|
|---|---|---|
|`@tauri-apps/plugin-dialog`|Folder chooser (open/create/clone project), "Save as" for exports|`platform/dialog.ts`|
|`@tauri-apps/plugin-opener`|Open a file in the external editor, reveal in the file manager|`platform/opener.ts`|

Register both in the Rust shell and allow them in the Tauri capabilities file.

> **Running in a plain browser** (without Tauri) the bridge calls fail, `EventsBridge` silently skips subscriptions, and `Bootstrap` falls through to the Project Picker. The UI is only fully functional inside the Tauri shell.

---

## 3. Tech stack

|Concern|Library|
|---|---|
|Framework|React 18, TypeScript 5.6 (strict), Vite 7 with `@vitejs/plugin-react` 5|
|State|Zustand 4 (`devtools`, `persist`)|
|UI primitives|Radix UI (`dropdown-menu`, `context-menu`, `dialog`, `switch`) + Tailwind CSS 3|
|Resizable layout|`react-resizable-panels` 2.x|
|Drag and drop|`@dnd-kit/core`, `sortable`, `utilities`|
|Editor|CodeMirror 6 (`state`, `view`, `commands`, `language`, `lang-markdown`, `@lezer/highlight`)|
|Validation|`zod` 4 (persisted UI config, `.mosaicplus/book.json`)|
|Toasts|`sonner`|
|Icons|`lucide-react`|
|Fonts|`@fontsource-variable/inter`, `lora`, `jetbrains-mono` (bundled, works offline)|
|Utilities|`clsx`, `tailwind-merge`|

Explicitly **not** used: React Router, TanStack Query, Redux.

---

## 4. Project structure

```
src/
├─ main.tsx                  Entry point (mounts <App/>, imports the store barrel)
├─ index.css                 Tailwind layers, CSS design tokens (light/dark), utility classes
│
├─ app/                      Composition root
│  ├─ App.tsx                Providers → EventsBridge → Bootstrap
│  ├─ Providers.tsx          Theme class management + <Toaster/>
│  ├─ EventsBridge.tsx       The ONLY subscriber to backend events
│  ├─ Bootstrap.tsx          Restores last project or shows the picker
│  └─ AppLayout.tsx          Sidebar + TopBar + TabsBar + domain area + editor panel
│
├─ backend/                  L0 — typed Tauri bridge (existing, untouched)
│  ├─ commands.ts  events.ts  errors.ts  invoke.ts  types.ts  index.ts
│
├─ platform/                 Thin wrappers over Tauri plugins (dialog, opener)
├─ lib/                      Pure helpers (paths incl. the `.mosaicplus/` constants, words, time, diff parser, markdown renderer, utils)
│
├─ state/                    L1 — Zustand stores
│  ├─ project.ts  editor.ts  structure.ts  versions.ts  book.ts
│  ├─ uiConfig.ts conflicts.ts notices.ts  lifecycle.ts types.ts  index.ts
│
├─ hooks/                    L2 — domain hooks (orchestrate stores + backend)
│
├─ shared/                   L3/L4 — components used by several domains
│  ├─ layout/    DomainSidebar, TopBar, TabsBar, FilePicker, ProjectPicker,
│  │             CloneDialog, ErrorBanner, ConflictModal
│  ├─ editor/    EditorPanel, EditorBody, MarkdownPreview
│  ├─ search/    SearchPalette
│  ├─ settings/  SettingsModal
│  └─ ui/        button, dialog, menu, switch, misc (L4 primitives)
│
└─ domains/                  L3 — feature components
   ├─ structure/ StructureDomain, FolderTree, Canvas, Piece, Connection, CanvasNavigator, CanvasToolbar, geometry
   ├─ versions/  VersionsDomain, CommitTree, CommitNode, CommitDetail, DiffView,
   │             CreateVersionModal, VersionsActionBar
   └─ book/      BookDomain, BookActionBar, ReadingOrder, Manuscript, ExportModal
```

Path alias: `@/*` → `src/*` (configured in `tsconfig.json` and `vite.config.ts`).

---

## 5. Architecture and layer rules

### 5.1 Layers

```
L4  shared/ui/*                   UI primitives (Radix/Tailwind) — no domain imports
L3  domains/*, shared/*           Feature components — may use L1, L2, L4
L2  hooks/*                       Orchestrate several stores + call the backend
L1  state/*, platform/*           Stores call the backend; EventsBridge is the only event subscriber
L0  backend/*                     Typed Tauri bridge (existing)
    app/*                         Composition root (may use everything)
```

### 5.2 Rules

1. **L3 components never import from `@/backend` (or `@tauri-apps/*`).** They call hooks (L2) or store actions (L1).
2. **L2 hooks** orchestrate multi-store operations and may call the backend.
3. **L1 stores** call the backend and expose typed actions.
4. **Only `EventsBridge` subscribes to backend events.**
5. **Every datum has exactly one owning store.** Others use `useXStore.getState()`.
6. **Backend types** reach L3 through `@/state`, which re-exports them (`export type * from "@/backend/types"`).

### 5.3 Enforcement

The layer rules are a convention upheld in review: this package ships **no ESLint configuration** (no
`eslint.config.js`, no `lint` script), so nothing fails automatically when a domain component imports `@/backend`.
Two things keep the code honest in practice: `tsc --noEmit` catches the type-level consequences, and the dependency
direction is small enough to check by search (`grep -rn "@/backend\|@tauri-apps" src/domains src/shared` must return
nothing).

If you want the rules enforced mechanically, add ESLint with `eslint-plugin-boundaries` (`default: "disallow"` plus an
allow-list per element type) and `no-restricted-imports` on `domains/**` and `shared/**`. The allow-list that
matches the rules above is:

|From|May import|
|---|---|
|`backend`|backend|
|`platform`|platform, lib|
|`lib`|lib|
|`state`|state, backend, platform, lib|
|`hooks`|hooks, state, backend, platform, lib|
|`ui`|ui, lib|
|`shared`|shared, ui, state, hooks, platform, lib|
|`domains`|domains, shared, ui, state, hooks, lib, platform|
|`app`|everything|
|`entry` (`main.tsx`)|app, state, lib|

### 5.4 Avoiding circular store dependencies

The store graph is intentionally acyclic:

```
conflicts → editor → structure, book, uiConfig, notices
project   → uiConfig, notices, lifecycle
versions  → notices, lifecycle           (does not import project)
```

- Project close is coordinated through `state/lifecycle.ts` (`onBeforeProjectClose` / `onProjectClosed`). Each store registers its own flush/reset callbacks; `projectStore.close()` just runs them.
- `versionsStore` does not read the project author. The `useCommitFlow` hook passes the author in.
- `notices` exposes `registerConflictSink` so it can route `CONFLICT` errors to `conflictsStore` without importing it.

> **Pitfall:** Zustand runs the initializer immediately inside `create(...)`. Never reference the store's own `useXStore` constant inside its initializer (it is still in the temporal dead zone). Use a module-level variable instead (see `flushPersistFn` in `state/book.ts`).

---

## 6. Application lifecycle

### 6.1 Mount order (`app/App.tsx`)

```tsx
<Providers>          // theme + toaster
  <EventsBridge />   // backend event subscription (renders null)
  <Bootstrap />      // restore project or show picker
</Providers>
```

### 6.2 Bootstrap sequence (`app/Bootstrap.tsx`)

1. `Providers` mounts (theme class on `<html>`, `Toaster`).
2. `EventsBridge` mounts and subscribes.
3. Persisted `uiConfig` is already hydrated from `localStorage` (validated by zod).
4. If `lastProjectPath` exists → `projectStore.open(path)`. On failure the path is cleared, an error line is shown on the picker, and flow continues at step 6.
5. On success, `bookStore.load()` runs (triggered by `info.path`), and — if the persisted domain is Structure — `StructureDomain` restores the persisted `selectedFolder` canvas once the tree is available.
6. No project (or open failed) → `ProjectPicker` (Open / Create / Clone). **The rest of the app is not mounted.**
7. Once `projectStore.info` is non-null → `AppLayout` renders with the persisted domain.

While booting, a centered logo is shown (no full-page spinner).

### 6.3 Closing a project

`projectStore.close()`:

1. `runBeforeClose()` — editor flushes all buffers, structure flushes the canvas, book flushes a pending `.mosaicplus/book.json` write.
2. `projectApi.flush()` then `projectApi.close()`.
3. `runClosed()` — every store resets its project-bound state; the editor panel is hidden.
4. `lastProjectPath` is cleared; `info` becomes `null` → the picker is shown.

The editor also flushes on `beforeunload`.

---

## 7. State stores

All stores are Zustand, wrapped in `devtools`. They are exported from `state/index.ts` as `useXStore` hooks (use `useXStore.getState()` outside React).

### 7.1 `projectStore` (`state/project.ts`) — persisted: none

**State**

|Field|Type|Notes|
|---|---|---|
|`info`|`ProjectInfo \| null`|`null` → picker is shown|
|`tree`|`DirEntryDto[]`|Flat listing from the backend|
|`gitStatus`|`GitStatus \| null`|Source of truth for "unversioned"|
|`dirty`|`number`|Pending + in-flight backend writes|
|`author`|`Author \| null`|See below|
|`loading`|`boolean`|Open/create/clone in progress|

**Derived:** `selectUncommittedCount(state)` = modified + added + deleted + untracked. It is **never stored**.

**Actions**

|Action|Behavior|
|---|---|
|`open(path)` / `create(path)`|Adopts the returned `ProjectInfo`, stores `lastProjectPath`, refreshes git status, resolves the author|
|`clone(url, dest)`|`gitApi.clone` then open `dest`|
|`close()`|See [6.3](#63-closing-a-project)|
|`refreshTree()` / `refreshGitStatus()`|Re-fetch from the backend|
|`flush()`|`projectApi.flush()`|
|`setAuthor(a)`|Updates state and persists to `uiConfig.settings`|
|`createFile`, `createFolder`, `renamePath`, `deletePath`|File operations; each refreshes the tree|
|`onTreeChanged()`, `onUncommittedChanged(count)`, `onDirtyChanged(count)`|Event handlers called by `EventsBridge`|

**Author resolution** (the bridge exposes no `git config`): Settings author if both name and email are set; otherwise the author of the latest commit (`gitApi.log(1, 0)`); otherwise `null` (the commit modal then warns).

### 7.2 `editorStore` (`state/editor.ts`)

**Tab**

```ts
interface Tab {
  id: string;            // `${kind}:${path}`
  path: string;
  kind: "current" | "parallel";
  label: string;
  readOnly: boolean;
  pinned?: boolean;
  hash?: string;         // short commit hash (parallel versions)
  currentPath?: string;  // present-day path of a parallel file
}
```

**State:** `tabs`, `activeTabId`, `buffers[tabId]`, `savedContent[tabId]`, `saveState[tabId]` (`"clean" | "pending" | "saving" | "error"`). `saveState` is **per tab** (an extension of the original single value).

**Autosave state machine**

```
clean ──setBuffer──▶ pending ──(300 ms)──▶ saving ──file:saved──▶ clean
                         │                     │
                         └── content equals saved ──▶ clean      └── write fails ──▶ error
```

- `setBuffer` also patches live previews in `structureStore` (piece excerpt) and `bookStore` (manuscript doc).
- "Saved" is displayed **only after** `file:saved` (`onFileSaved`); `fileApi.write` resolving moves the tab to `saving`, not `clean`.
- `flush(tabId)` is called on tab close, project close, and `beforeunload`.

**Actions**

|Action|Behavior|
|---|---|
|`open(path, opts?)`|Reads the file if not already open, adds the tab, activates it, shows the editor panel. `opts`: `kind`, `label`, `readOnly`, `hash`, `currentPath`|
|`close(id)`|Flushes, removes the tab, activates a neighbor. Closing the **last** tab hides the panel|
|`closeOthers`, `closeAll`, `closeByPath`|Respect `pinned` where applicable|
|`activate(id)`, `togglePin(id)`, `reorder(from, to)`|Tab management|
|`setBuffer`, `flush`, `flushAll`|Editing / saving|
|`reloadFromDisk(path)`|Replaces the buffer with disk content (clean state)|
|`returnToPresent(id)`|Closes a parallel tab and opens its `currentPath`|
|`onFileSaved(path)`|Marks the in-flight content as saved if the buffer still equals it|
|`onExternalChange(path, kind)`|Clean tabs follow disk (or close on `Removed`); dirty tabs are left to the conflict flow|

### 7.3 `structureStore` (`state/structure.ts`) — persists `selectedFolder` only

**`selectedFolder`** is `null` when nothing is selected, **`""` for the project root** and a project-relative path for
any other folder. The root has a real canvas, exactly like every other folder, so code must compare with
`=== null` (never test it for truthiness).

**State:** `selectedFolder`, `canvas` (`CanvasMeta \| null`), `canvasDirty`, `canvasLoading`, `edgeResolutions`
(per-connection status from the reading flow), `selection` (piece paths), `tool` (`"select" \| "hand"`),
`excerpts[path]` (`{ title, excerpt, words }`).

**Actions**

|Action|Behavior|
|---|---|
|`selectFolder(folder, files?)`|**Awaits `flush()` first** so no edits are lost, then loads the canvas (`canvasApi.load`; `NOT_FOUND` means "no canvas saved yet" and starts from an empty one). `files` are the folder's direct pieces (see `canvasEntriesForFolder`)|
|`reloadCanvas()`|Flush then reload the current folder|
|`recreateFromVirtualLayout()`|Rewrites the canvas file from the in-memory layout (the "Retry"/repair path)|
|`renamePaths(from, to)` / `removePaths(path)`|Keep the canvas, selection and excerpts consistent after a rename/delete in the tree|
|`updatePiece`, `addPiece`, `removePiece`|Mutate pieces (removal also drops attached connections)|
|`addConnection`, `updateConnection`, `removeConnection`|Connection ids are `max(id) + 1`|
|`setViewState(pan, zoom)`|Stored in `canvas.view_state`|
|`refreshEdgeResolutions()`|Debounced `canvasApi.readingOrder(folder)`; fills `edgeResolutions` so overridden arrows can be painted|
|`setSelection`, `setTool`|UI state|
|`loadExcerpts`, `patchExcerpt`|Card previews|
|`flush()`|Save now|

**Autosave (500 ms) with a single-flight guard**

- Every mutation marks `canvasDirty` and (re)starts a 500 ms timer.
- `flush()` shares one in-flight promise; edits that happen _while saving_ trigger exactly one more pass.
- On failure the dirty flag is restored and the error is reported.
- There is no backend event for canvas saves — the resolved promise is the confirmation.

**Virtual layout.** Markdown files and non-empty directories that are direct children of the selected folder and are
missing from `canvas.pieces` are laid out in a 3-column grid _in memory only_. They become persisted the first time the
canvas is edited. The same applies to a folder (or the project root) that has no canvas file yet.

### 7.4 `versionsStore` (`state/versions.ts`)

**State:** `log`, `hasMore`, `page`, `selectedId`, `compareId`, `diff`, `isRoot`, `diffMode` (`"commit" | "current"`), `stats[commitId]`, `filters` (`{ query, path }`), `fileTouchIds`, `unpushed`, `createOpen`, loading flags (`loadingLog`, `loadingMore`, `loadingDiff`), `busy` (`push`, `pull`, `commit`).

**Actions**

|Action|Behavior|
|---|---|
|`loadLog({ reset })` / `loadMore()`|Pages of 50 via `gitApi.log`; with a path filter it uses `gitApi.fileHistory` (not paginated). Auto-selects HEAD if nothing is selected and prefetches stats for the first 12 commits|
|`selectCommit(id)`|Loads the diff (see below)|
|`setCompare(id)`|Compare two commits (older → newer)|
|`setDiffMode(mode)`|`"commit"`: parent → selected. `"current"`: selected → HEAD|
|`setFilters(patch)`|Changing `path` reloads the log; `query` is applied client-side by `selectVisibleLog`|
|`loadFileHistory(path)`|Fills `fileTouchIds` (accent dot on nodes that touched the open file)|
|`createCommit(message, author)`|Commit, toast, reload the log, select the new commit, `unpushed += 1`|
|`push()` / `pull()`|Toasts; `pull` returns the `PullReport` so the caller can route conflicts|
|`openParallel(id)`|Returns the parallel folder from `checkoutParallel`|
|`restore(id)`|`gitApi.restore`, toast, reload log|
|`onUncommittedChanged()`|300 ms debounce, probes HEAD with `log(1, 0)` and reloads only if HEAD moved|

Diff loading is protected by a token so a slow response never overwrites a newer selection. A commit's diff is taken against its first parent (`CommitInfo.parents[0]`). A commit without parents is the root commit: `isRoot` is set and no diff is requested.

### 7.5 `bookStore` (`state/book.ts`)

The manuscript is **generated from a canvas graph**: the author picks a source canvas (any folder, or the project
root) and the backend resolves its reading order from the pieces and arrows. The Book domain does not reorder files by
hand.

**State:** `sourceFolder` (`string \| null`; `""` is the project root), `readingOrder` (document occurrences, paths may
repeat), `orderFolder`, `orderLoading`, `orderWarnings` (`ExportWarning[]`), `includeToc`, `numberChapters`,
`readingView`, `originLabels`, `saving`, `exporting`, `loaded`, `docs[path]` (`{ text, title, words }`).

**`.mosaicplus/book.json`** (validated with zod; invalid content falls back to the defaults and shows a warning toast):

```json
{ "version": 2, "sourceFolder": "manuscript", "includeToc": true, "numberChapters": true }
```

Files with `version: 1` (the former manual `readingOrder`) still load, but carry no source canvas.

|Action|Behavior|
|---|---|
|`load()`|Reads and validates the book file (a missing file means defaults), then regenerates the order|
|`selectSource(folder)`|Chooses the source canvas, persists it and reloads the order|
|`refreshOrder()`|Flushes the structure store if it shows the same folder, calls `canvasApi.readingOrder(sourceFolder)`, stores `paths` and `warnings`, then loads the documents. Protected by a request id so a slow answer never overwrites a newer one|
|`renamePaths(from, to)` / `removePaths(path)`|Follow tree renames/deletes (a deleted source clears the selection)|
|`setOptions(patch)`|`includeToc`, `numberChapters` — persisted|
|`toggleReadingView`, `toggleOriginLabels`|View flags|
|`loadDocs`, `patchDoc`|Document cache (patched live while typing)|
|`export(format, output)`|Refreshes the order, flushes pending persistence, then calls `exportApi.markdown`/`docx` with `source: { type: "folder", folder: sourceFolder }` and `ordering: "reading_flow"`; toasts the result|

Persistence is debounced (400 ms) and **serialized** through a promise chain so writes never overlap. If
`fileApi.write(BOOK_FILE)` fails with `NOT_FOUND` (the file does not exist yet) it falls back to `fileApi.create` and
writes again; the backend creates `.mosaicplus/` on demand.

### 7.6 `uiConfigStore` (`state/uiConfig.ts`) — persisted in `localStorage` (`mosaicplus.ui`)

|Field|Persisted|Notes|
|---|---|---|
|`domain`|✅|`"versions" \| "structure" \| "book"`|
|`theme`|✅|`"light" \| "dark" \| "system"`|
|`editorWidth`|✅|**Pixels**, min 300|
|`panelWidths`|✅|Percent layouts per `PanelGroup` key|
|`settings`|✅|`authorName`, `authorEmail`, `advancedMode`|
|`lastProjectPath`|✅|Used by Bootstrap|
|`pieceColors`|✅|`path → color` (no backend field exists)|
|`connStyles`|✅|`"<folder>:<id>" → { dashed, straight }` (no backend field exists)|
|`editorVisible`, `editorMaximized`|❌|Transient|

On hydrate, the persisted blob is parsed with a zod schema (`merge`); anything malformed falls back to defaults.

### 7.7 `conflictsStore` (`state/conflicts.ts`)

`conflicts: FileConflict[]` (`{ path, kind, at }`), `activePath`.

|Action|Behavior|
|---|---|
|`push(event)`|Adds/replaces by path; first conflict becomes active|
|`resolveKeepMine(path)`|Writes the editor buffer over the disk file, dismisses|
|`resolveKeepDisk(path)`|Reloads from disk (or closes the tab for `DeletedExternally`), dismisses|
|`dismiss(path)`, `setActive(path)`|Housekeeping|

### 7.8 `noticesStore` (`state/notices.ts`) — extra store

Central error funnel `report(error, context?)` and the current `banner`. See [15. Error handling](#15-error-handling).

---

## 8. Backend integration

### 8.1 Bridge surface (`src/backend`, read-only)

|API|Commands|
|---|---|
|`projectApi`|`open`, `create`, `close`, `flush`, `dirtySummary`, `reconcile`, `recentList`, `recentRemove`|
|`fileApi`|`read`, `write`, `create`, `rename`, `delete`, `list`, `tree`, `snapshot`, `createDir`, `resolveConflict`|
|`canvasApi`|`load(folder)`, `readingOrder(folder)`, `save(folder, meta)`, `create(folder)` — `folder` may be `""` (the project root)|
|`gitApi`|`status`, `commit`, `log`, `diff`, `fileHistory`, `blame`, `fileAt`, `checkoutParallel`, `restore`, `clone`, `push`, `pull`|
|`exportApi`|`markdown(opts)`, `docx(opts)`|

The app's own files are addressed by path through `fileApi` (`BOOK_FILE`) and `canvasApi` (canvases); the helpers
`APP_DIR`, `BOOK_FILE`, `canvasFilePath(folder)`, `isAppPath(path)` and `canvasFolders(tree)` live in `lib/paths.ts` and
mirror the backend layout (`.mosaicplus/…`). The backend never lists `.mosaicplus/` in the tree.

Errors are normalized into `MosaicBackendError` with a stable `code` (`IO`, `INVALID_PATH`, `INVALID_METADATA`,
`NOT_FOUND`, `ALREADY_EXISTS`, `UNSUPPORTED`, `GIT`, `CONFLICT`, `NOT_A_PROJECT`, `NO_PROJECT_OPEN`, `AUTH_REQUIRED`,
`EXPORT`, `INTERNAL`).

### 8.2 Events and `EventsBridge`

`app/EventsBridge.tsx` is the **only** subscriber (via `listenBackendEvents`). Mapping:

|Event|Reaction|
|---|---|
|`file:saved`|`editorStore.onFileSaved(path)`|
|`file:save-failed`|`editorStore.onSaveFailed(path, kind, message)`; an error toast when the failure has no path (and is not a drift)|
|`file:external-change`|`editorStore.onExternalChange(path, kind)`; on `Removed`, `structureStore.removePaths` and `bookStore.removePaths` (except for the book file and the open canvas file); then `projectStore.refreshTree()` and, when the change concerns the open canvas (its file `canvasFilePath(folder)` or a created/removed entry inside the folder — the root counts) and it has no unsaved edits, the canvas is reloaded; the same test on the Book source refreshes the reading order; a change to `BOOK_FILE` reloads the book settings|
|`file:conflict`|`conflictsStore.push(event)` + warning toast|
|`project:dirty-changed`|`projectStore.onDirtyChanged(count)`|
|`project:uncommitted-changed`|`projectStore.onUncommittedChanged(count)` (refreshes git status) **and** `versionsStore.onUncommittedChanged()` (keeps the commit tree fresh without a manual refresh)|
|`project:tree-changed`|`projectStore.onTreeChanged()`|
|`project:resync`|Reloads tree, dirty counter and git status, re-reads clean open tabs (discarding those whose file is gone), reloads the selected canvas if it has no unsaved edits, and reloads the book settings|

The effect handles React StrictMode double-mounting with a `cancelled` flag so listeners never leak.

### 8.3 Data model notes

- `CanvasMeta.pieces` is a map `ProjectPath → PieceLayout { x, y, w, h, collapsed }`; connections are `{ id, from, to, label }`; `view_state` is `{ pan_x, pan_y, zoom }`.
- `FileDiff.textual` is parsed as a **unified diff** by `lib/diff.ts`; `FileDiff.canvas` (`CanvasDiff`) feeds the Canvas tab of the commit detail.
- `CommitInfo.timestamp` is in **seconds**; `DirEntryDto.modified_ms` is in milliseconds.

---

## 9. Hooks reference

All hooks live in `src/hooks/` and are re-exported from `hooks/index.ts`.

|Hook|Returns|Responsibility|
|---|---|---|
|`useOpenFile()`|`(path, opts?) => Promise<tabId \| null>`|**Rule 1.** Opens/activates a tab, shows the editor, dispatches `mosaic:focus-editor` so CodeMirror takes focus|
|`useSelectFolder()`|`(folder) => Promise<void>`|Computes the folder's pieces from the tree (`canvasEntriesForFolder`: Markdown files and directories containing Markdown; hidden entries excluded; `""` is the project root) and calls `structureStore.selectFolder` (which flushes first)|
|`useCommitFlow()`|`{ author, changedFiles, busy, submit(message) }`|Flushes editor, canvas and backend, then `createCommit`; refreshes git status. The **only** path to a commit|
|`useSync()`|`{ state, label, ahead, behind, upstream, busy, send, receive, reload }`|`state` is `"synced" \| "ahead" \| "behind" \| "diverged" \| "conflict" \| "no-remote"`, derived from `gitStatus.ahead/behind/upstream`; `label` is the text for the sync chip. `receive` routes pull conflicts to `conflictsStore` and refreshes tree/status; `reload` re-syncs stores after a pull|
|`useExportBook()`|`{ exportBook(format), exporting }`|Shows the native "save as" dialog, then `bookStore.export`|
|`useConflictResolution()`|`{ conflicts, active, setActive, keepMine, keepDisk, later }`|Wraps `conflictsStore` with toasts|
|`useProjectPicker()`|`{ loading, openExisting, openPath, createNew, cloneRepo, closeProject }`|Folder dialogs + project lifecycle|
|`useFileOps()`|`{ newFile, newFolder, rename, move, remove, revealOnCanvas, openInExternalEditor, revealOnDisk, viewHistory }`|File-system operations with tab/canvas bookkeeping|
|`useCanvasActions()`|`{ createPieceAt, addExistingPiece }`|Create `untitled.md` at a canvas point, or add an existing file (drag from the tree)|
|`useParallelVersion()`|`{ openFolder(commitId), openFileAtVersion(commitId, path) }`|`openFolder` exports the version to a sibling folder and reveals it; `openFileAtVersion` opens a read-only tab of a Markdown file at that commit (`gitApi.fileAt`, no checkout)|
|`useUnversioned()`|`Set<string>`|Paths with changes not yet in a version (amber dot)|
|`usePanelSizes(key, fallback)`|`{ initial, onLayout }`|Persisted percentage layout for a `PanelGroup`|

---

## 10. UI layers and shared components

The window is composed of five layers; only **Layer 3** changes when the domain changes.

```
┌────┬──────────────────────────────────────────────┐
│ L0 │ L1  TopBar (project menu · search · tools)   │
│ S  ├──────────────────────────────────────────────┤
│ i  │ L2  TabsBar                                  │
│ d  ├───────────────────────────────┬──────────────┤
│ e  │ L3  Domain area               │ L4  Editor   │
│ b  │ (Structure / Versions / Book) │ (optional)   │
│ a  │                               │              │
│ r  │                               │              │
└────┴───────────────────────────────┴──────────────┘
```

### 10.1 Layer 0 — `DomainSidebar`

76 px rail with the mosaic logo and three entries (Versions, Structure, Book). The active entry has a tinted background and a left accent bar. No status indicators.

### 10.2 Layer 1 — `TopBar`

- **Project menu:** Open, Create, Clone (dialog), Reveal in file manager, Close.
- **`SearchPalette`:** flex-1 field; `Cmd/Ctrl+K` focuses it. Results: files (up to 6), already-loaded commits (up to 4), settings entries. Arrow keys / Enter / Escape supported.
- **Right cluster:** keyboard-shortcuts cheat sheet; **sync menu** (Send, Receive, Reload project) with a state dot (green = synced, amber = ahead, red = conflict); avatar menu (author, Settings); overflow menu (Settings, toggle theme, Close project).

### 10.3 Layer 2 — `TabsBar`

- Never collapses: shows `No file open` plus the trailing `+` (opens `FilePicker`) when empty.
- Each tab: file icon, name, amber dot (unversioned), blue dot (autosave pending/saving), pin icon, hover `…` menu, close `×`. Middle-click closes.
- Menu / context menu actions: Close, Close others, Close all, Pin/Unpin, Reveal in folder tree, Reveal on canvas.
- Tabs are reorderable with dnd-kit (horizontal sortable).
- The active tab has a lighter background and an accent underline. Parallel tabs show a branch icon.

### 10.4 Layer 3 — domain area

Rendered by `AppLayout` inside a horizontal `PanelGroup`. Each domain has its own sub-splits whose sizes are persisted per domain key (`structure`, `versions`, `book`).

### 10.5 Layer 4 — Editor (`EditorPanel`)

Shown only when `editorVisible && activeTabId !== null`.

- **Resizable**, min 300 px, width persisted (px) in `uiConfigStore`.
- **Header:** file icon + name; actions: view toggle (cycles Write → Split → Preview), focus mode (maximize), close panel.
- **Breadcrumb** (e.g. `MANUSCRIPT / ACT-1 / CHAPTER-1.MD`, uppercase, muted) above the body.
- **Body:** `EditorBody` (CodeMirror 6) and/or `MarkdownPreview`.
- **Footer:** `N words` + `Saved | Unsaved | Saving… | Could not save`; `External editor` link.
- **Parallel version:** a banner `⚠ Parallel version · <hash> · read-only` with a **Return to present** button; the body is read-only.
- Closing the panel does **not** close tabs; clicking a tab reopens it; closing the last tab closes the panel.

**`EditorBody` details**

- One `EditorView` for the whole panel; per-tab `EditorState` (undo history, selection) is cached in a `Map` and swapped on tab change.
- The store buffer is the source of truth: typing flows to `setBuffer`; external reloads are dispatched into the view (guarded by a `silent` flag to avoid feedback loops).
- Read-only is a `Compartment` (`EditorState.readOnly` + `EditorView.editable`).
- Listens for `mosaic:focus-editor` to take focus.
- Styling uses the CSS design tokens, so it follows the light/dark theme automatically; Markdown headings, quotes, emphasis and code have a `HighlightStyle`.

### 10.6 Other shared components

|Component|Purpose|
|---|---|
|`FilePicker`|Dialog with search + file list. Used by the tabs `+` and by Book "add file" (`markdownOnly`, `exclude`)|
|`ProjectPicker`|Full-screen Open / Create / Clone|
|`CloneDialog`|URL input, then folder chooser|
|`SettingsModal`|Author name/email, theme, advanced mode|
|`ErrorBanner`|Top-of-domain danger banner + pending-conflicts banner with **Review**|
|`ConflictModal`|"Keep my version / Keep version on disk / Decide later" (accept deletion for `DeletedExternally`)|

### 10.7 L4 primitives (`shared/ui`)

`Button` (primary / secondary / ghost / danger; sm / md / icon), `Menu*` (dropdown) and `Context*` (context menu), `Dialog`, `Switch`, and `misc`: `StatusDot`, `Avatar`, `Kbd`, `Input`, `Eyebrow`, `Spinner`, `EmptyState`, `MosaicLogo`.

---

## 11. Domains

### 11.1 Structure

Layout: **Folder tree** (default 24 %) | **Canvas** (76 %), with the editor beside them when open.

#### Folder tree (`FolderTree`)

- Header `Folders & files` with a `+` menu (New folder / New file in the selected folder or the project root) and a **filter** field.
- The first row is **Project root**: selecting it opens the root's canvas (`selectedFolder === ""`), like any folder. The list under it is built from the flat listing (`buildTree`): hidden entries are omitted (the backend already hides `.mosaicplus/`); folders first, then files, alphabetical; folders are implied by file paths.
- Rows: chevron + icon + name; amber dot for unversioned files; a small grid icon on folders that contain Markdown documents (they can be shown as a canvas); the selected folder and the file open in the editor are highlighted.
- Interactions: click folder → select + load canvas (`useSelectFolder`); click file → `useOpenFile`; drag a file or a non-empty folder onto the canvas (native HTML5 drag, MIME `application/x-mosaic-path`) → add as a piece.
- Context menu: Reveal in editor, Reveal on canvas, New file here, Rename…, Move…, Delete (confirmation shows the full path; the OS trash is used). Renaming or deleting a folder also moves or removes its canvases — that is done by the backend.
- Footer legend explains the grid icon.

#### Canvas (`Canvas`)

- **Ribbon:** breadcrumb (`project` › folder › …; the current level is not clickable and every parent navigates); Select / Pan tools; **Connect** (enabled when exactly 2 pieces are selected); `…` menu (Add piece, Fit to screen, Reload canvas).
- **The project root is a canvas too**: its pieces are the root's Markdown files and folders. A folder without a saved canvas starts from the virtual grid ([§7.3](#73-structurestore-statestructurets--persists-selectedfolder-only)).
- **Surface:** 24 px dotted grid that follows pan/zoom; the world is a CSS-transformed layer (`translate` + `scale`).
- **Pan/zoom:** Pan tool, middle mouse button, or `Space` + drag pans; mouse wheel pans; `Ctrl/Cmd` + wheel zooms around the cursor (0.25×–2×). Pan/zoom are saved to `view_state` (debounced).
- **Pieces (`Piece`):** card with file name, optional amber dot, `…` menu, title (serif) and excerpt. Collapsed cards show only the header with an expand chevron. Selected cards get an accent border and four corner resize handles. Folder pieces are cards for non-empty directories.
    - Drag: `@dnd-kit` (`distance: 4` activation so clicks still work); deltas are divided by zoom; dragging a selected piece moves the whole selection; connections follow live.
    - Menu: Open in editor, Open in external editor, Collapse/Expand, View history, color (Default / Sage / Sand / Sky / Rose), Remove from canvas (**does not delete the file**).
    - **Semantic zoom:** below 60 % zoom, cards show titles only.
- **Selection rules:** click selects and opens the file (`useOpenFile`); `Ctrl/Cmd+click` toggles multi-select without opening; clicking empty space clears the selection. A card **never** becomes a text input.
- **Create piece:** double-click empty space → creates `untitled.md` (unique name) at that point and opens it in the editor.
- **Connections:** Bezier (or straight) arrows between the facing sides of two cards. The label chip sits at the curve midpoint; double-click to edit inline (Enter commits, Escape cancels). Right-click → edit label, straight/curved, solid/dashed, remove. `Delete`/`Backspace` removes the selected connection. **Overridden arrows** — those whose precedence the generated reading order could not keep (`edgeResolutions`) — are drawn in red and thicker, with a tooltip saying whether a cycle or a heavier chain caused it.
- **Navigator (`CanvasNavigator`):** bottom right, only when the content does not fit the viewport — a clickable, draggable mini-map with zoom controls under it.
- **Bottom toolbar (`CanvasToolbar`):** `Canvas view · Write in the editor` hint; zoom `− 100 % +` (disabled at the limits), a 100 % reset and a _fit_ button.
- **Empty states:** `Select a folder to view its canvas`; `Nothing on this canvas yet` + `+ New file`; load failure with a **Retry** button.

### 11.2 Versions

Layout: **Commit tree** (34 %) | **Commit detail** (66 %), with a full-width **action bar** (48 px) at the bottom.

#### Commit tree (`CommitTree`, `CommitNode`)

- Header: `Version history` + current branch name.
- **Ghost node** at the top: dashed amber circle, `Unversioned changes`, and `N files · working folder`. Clicking opens the _Create version_ modal.
- **Commit nodes** (newest first): relative time, bold message, summary line (`3 files · +94 −32 words` once stats are loaded, or `Project created` for the root). HEAD has an accent ring and a `HEAD` chip; nodes touching the open file show a small accent dot on the left.
- **Virtualized windowing:** fixed 84 px rows with overscan; more commits load near the bottom (`loadMore`).
- **Interactions:** click selects; `Ctrl/Cmd+click` toggles comparison with another commit. Context menu: Open as parallel folder, Restore this version (with confirmation), Copy message, View changed files.
- A path filter (set by _View history_) shows a chip with **Clear**.

#### Commit detail (`CommitDetail`, `DiffView`)

- `SELECTED VERSION` (or `Comparing two versions`) + `branch · shortHash`; large serif heading; author avatar, full date; `N files changed`, `+X words`, `−Y words`.
- Actions: **Open as parallel folder**, **Restore this version**.
- Tabs: **Text**, **Canvas**, **Files N**, plus a `Read-only comparison` label.
- **Comparison base:** `This version's changes` vs `Selected version → Current file`.
- **Text:** one `DiffView` per file — header (`path`, `+N −M`, click opens the _current_ file), dual line numbers, add/delete tinting (deletions struck through), and `··· N unchanged lines` dividers between hunks. Read-only.
- **Canvas:** SVG ghost overlay for moved pieces (dashed = before, solid = after) plus a list of added/removed pieces and connections.
- **Files:** list of changed files; clicking one filters the Text tab to it.
- Clicking a file in a diff opens the **current** version in the editor. To read an old version use _Open as parallel folder_.

#### Action bar (`VersionsActionBar`)

`+ Create version` (primary) · sync chip (`Synchronized`, `N ahead`, `Conflicts`) · `Send` · `Receive` · `Filters` menu · `Search commits...` field.

#### Create version modal (`CreateVersionModal`)

- Autofocused message textarea (`Cmd/Ctrl+Enter` submits).
- Author line `Author: Name <email>`, or a warning when no author is configured.
- Changed-files list (all checked and disabled — see [limitations](#16-known-limitations-and-backend-gaps)).
- `Cancel` / `Create version`; shows a spinner while committing.

### 11.3 Book

Layout: **Action bar** on top, then **Reading order** (24 %) | **Manuscript** (76 %). The manuscript is generated from the
graph of a canvas ([§7.5](#75-bookstore-statebookts)); nothing is reordered by hand here — to change the order, change the
arrows on the canvas.

#### Action bar (`BookActionBar`)

Title `Book`; a **canvas selector** (`Select a canvas`, `Project root`, then every folder that contains Markdown —
`canvasFolders(tree)`); **Export** (Markdown / DOCX → `ExportModal`); **Preview** (toggles _reading view_). Export and
Preview are disabled while there is no source or no document.

The selector's `<option>` values carry a prefix (`dir:`) because the project root is the empty folder name and
therefore cannot be an option value on its own.

#### Reading order (`ReadingOrder`)

- Header `Reading order` + `From canvas graph`.
- **Graph warnings** above the list, one line each: a piece that branches, pieces that converge, separate connected sections, a broken cycle, a missing or skipped document, an empty canvas.
- Each row: file icon, zero-padded index, bold file name, title, and `section · N words`; amber dot if unversioned; the row matching the active editor tab gets a tinted background and a left accent bar. Click opens the file (**Rule 1**).
- The list is read-only. A piece can appear more than once (a junction repeated as context for a branch).
- Footer: `N document occurrences in manuscript`. Empty state: `Generating reading order…` or `No Markdown pieces in this graph.`

#### Manuscript (`Manuscript`)

- Strip: `MANUSCRIPT` and a toggle (`Annotated view` / `Reading view · Origins visible/hidden`).
- A centered "page" with:
    - **Title block:** title from `front-matter/title.md` (or the project name), author, and a dedication line from `front-matter/dedication.md`. These two files are consumed by the title block and not rendered as sections.
    - **Contents** (if `includeToc`): two columns, numbered, clickable (smooth-scroll to the section). Unnumbered entries (e.g. files starting with `interlude`) show `—`.
    - **Sections:** each file shows an origin chip (`03 path · N words`), a heading (`1. Title` when `numberChapters`), the rendered body, and a centered divider `end of path ↗`.
- **Read-only.** Clicking a block calls `useOpenFile(sourcePath)`; the block matching the active tab gets a left accent bar and tint.
- **Reading view** hides origin chips and dividers.
- Empty state: `Select a canvas graph with Markdown pieces`.

#### Export (`ExportModal`)

Toggles for table of contents and chapter numbering, then the native "save as" dialog; the export uses the source canvas
and `ordering: "reading_flow"`. On success a toast reports the number of exported documents and warnings.

---

## 12. Cross-cutting behaviors

### Rule 1 — Universal file-click contract

Every click on a file — canvas piece, folder-tree row, tab, manuscript block, reading-order row, diff header — goes through `useOpenFile(path)`: activate/open the tab, show the editor, focus CodeMirror.

### Rule 2 — Viewers are read-only

Canvas, commit tree, diff and manuscript do not edit text. Allowed inline edits are canvas data only: arrow labels, piece positions/sizes/colors.

### Rule 3 — Debounced autosave, manual commit

Files: 300 ms. Canvas: 500 ms. `.mosaicplus/book.json`: 400 ms. `git.commit` is invoked **only** from `useCommitFlow` (Create version modal).

### Rule 4 — Loading states

Every async action shows a subtle inline indicator (`Spinner`, disabled buttons). There are no full-page spinners except the brief boot logo. Toasts confirm: version created, push, pull, export, conflict detected, restore.

### Rule 5 — Error handling

See [15. Error handling](#15-error-handling).

### Keyboard and mouse shortcuts

|Action|Shortcut|
|---|---|
|Focus search|`Cmd/Ctrl + K`|
|Close a tab|Middle-click|
|Create a piece|Double-click empty canvas|
|Multi-select pieces|`Cmd/Ctrl + click`|
|Compare two versions|`Cmd/Ctrl + click` on a second commit|
|Pan canvas|`Space` + drag, middle mouse, Pan tool, or wheel|
|Zoom canvas|`Ctrl/Cmd + wheel`, toolbar buttons|
|Delete selected connection|`Delete` / `Backspace`|
|Submit commit message|`Cmd/Ctrl + Enter`|

### Empty and edge states

|Situation|UI|
|---|---|
|No project|`ProjectPicker` full-screen|
|No tabs|Tabs bar shows `No file open` + `+`|
|No folder selected|`Select a folder to view its canvas`|
|Folder without files|`This folder has no files yet` + `+ New file`|
|No commits|`Project created · just now`|
|No selected version|`Select a version to see what changed`|
|Empty reading order|`Select files to compose the manuscript` + `+ Add files`|
|Conflict detected|Top banner + modal|
|Parallel version open|Editor banner with `Return to present`|

---

## 13. Design system

### 13.1 Tokens (`src/index.css`)

Colors are CSS variables on `:root` (light) and `.dark`, surfaced to Tailwind as semantic names (`bg-bg`, `text-muted`, `border-border`, …).

|Token|Light|Dark|Use|
|---|---|---|---|
|`--bg`|`#faf9f5`|`#181b19`|App background|
|`--rail`|`#eae9e2`|`#121412`|Sidebar, tab strip|
|`--field`|`#f0efe8`|`#212522`|Inputs, diff headers|
|`--soft`|`#e6ebe1`|`#26332b`|Selected rows|
|`--hover`|`#f1f0ea`|`#1e221f`|Hover|
|`--border`|`#dedfd6`|`#2c322d`|1 px borders|
|`--fg` / `--muted` / `--faint`|`#2a312c` / `#6c736b` / `#9aa096`|`#e4e7e1` / `#97a098` / `#6c746d`|Text|
|`--accent`|`#536f5a`|`#86a78f`|Sage accent|
|`--amber`|`#cf9f5e`|`#d4a560`|Unversioned dot|
|`--blue`|`#6e92c7`|`#7fa0d4`|Autosave dot|
|`--card`, `--canvas`|`#fcfbf8`, `#f4f3ec`|`#1d211e`, `#161917`|Cards, canvas|
|`--del-*` / `--add-*`|salmon / green tints|dark equivalents|Diff|

> The colors were taken from the reference screenshots (sage-green palette).

### 13.2 Typography

- **Inter** — UI.
- **Lora** — editorial serif for canvas cards, editor, diffs, commit titles and the manuscript.
- **JetBrains Mono** — commit hashes and paths in code-like contexts.

### 13.3 Shape, spacing and motion

- Radii: 6 px cards, 4 px inputs, full for dots.
- 1 px muted borders; spacing follows the 4/8/12/16/24/32 scale.
- Motion: 120–160 ms ease-out; menus use a small pop, dialogs fade in; status dots are never animated.
- Canvas background: 24 px dot grid via `radial-gradient`, scaled with zoom.

### 13.4 Theming

`Providers` toggles the `dark` class on `<html>` from `uiConfigStore.theme`; `"system"` follows `prefers-color-scheme` live. Changing the theme from the Settings modal, the avatar/overflow menu, or the search palette updates it everywhere (CodeMirror included, since it uses the CSS variables).

---

## 14. Persistence reference

|What|Where|Mechanism|
|---|---|---|
|UI preferences (domain, theme, editor width, panel sizes, settings, last project, piece colors, connection styles)|`localStorage["mosaicplus.ui"]`|Zustand `persist` + zod validation on hydrate|
|Selected folder|`localStorage["mosaicplus.structure"]`|Zustand `persist` (`selectedFolder` only)|
|File content|Project files via `fileApi.write`|Autosave (300 ms)|
|Canvas layout, connections, view state|`<project>/.mosaicplus/canvases/<folder>/.canvas.json` (root: `.mosaicplus/canvases/.canvas.json`) via `canvasApi.save`|Autosave (500 ms), single-flight|
|Book source canvas & export options|`<project>/.mosaicplus/book.json` via `fileApi.write`|Debounced (400 ms), serialized|
|Versions|Git (backend)|Manual, via Create version|

Not persisted across restarts: open tabs, editor visibility, selection, compare state, filters.

---

## 15. Error handling

All errors are funneled through `noticesStore.report(error, context?)`:

|Error|Presentation|
|---|---|
|`IO`, `INVALID_PATH`, `INVALID_METADATA`, `NOT_FOUND`, `ALREADY_EXISTS`, `UNSUPPORTED`, `GIT`, `EXPORT`, `AUTH_REQUIRED`, `NOT_A_PROJECT`, `NO_PROJECT_OPEN`|Inline **danger banner** at the top of the domain (`ErrorBanner`), dismissible|
|`CONFLICT`|Routed to `conflictsStore` (via the registered sink) → banner + `ConflictModal`; falls back to a warning toast if no path is provided|
|Anything else (`INTERNAL`, plain `Error`s)|**Toast**|
|Conflict events from the backend (`file:conflict`)|`conflictsStore.push` + warning toast|

Stores catch backend errors themselves (e.g. a failed canvas save restores `canvasDirty`; a failed file write sets that tab to `error`), so components rarely need `try/catch`.

---

## 16. Known limitations and backend gaps

These are places where the bridge does not expose what the specification assumed. Each is handled with a documented fallback:

|Area|Limitation|Current behavior|
|---|---|---|
|Partial commits|`git_commit` takes no file list|Create-version checklist is read-only; **all** changes are committed|
|Branch graph|The commit tree is drawn as a single list|A commit's diff is taken against `parents[0]`; merge commits show their first parent|
|Sync status|`behind` only changes on pull (there is no fetch-only command)|`useSync` derives `synced / ahead / behind / diverged / conflict / no-remote` from `gitStatus`|
|Author|`ProjectInfo` has no author|Settings → latest commit author → none|
|Piece color / arrow style|`PieceLayout` / `Connection` have no such fields|Stored locally in `uiConfigStore` (per machine, not in the project)|
|Canvas-bearing folders|There is no per-folder flag: any visible folder (and the project root) can be a canvas|The tree marks folders that contain Markdown (`canvasFolders`); the canvas file is created on the first edit|
|Unplaced files|Backend does not auto-populate canvases|Markdown files missing from the canvas are laid out in a virtual grid until the first edit|
|Unchanged-lines dividers|Only diff hunks are available|The `··· N unchanged lines` divider is informational (not expandable)|
|Multi-line preview|Preview renders headings, paragraphs, quotes, `**bold**`, `*italic*`, `` `code` `` only|Lists, tables, images and links are shown as plain text|

### Deferred to v2 (intentionally not implemented)

Blame UI, visual canvas diff, merge conflict resolver beyond _keep mine / keep disk_, global manuscript text search, multi-select operations on the commit tree beyond Ctrl+click compare, branch create/merge/rebase UI, multi-window parallel projects.

---

## 17. Extending the app

### Add a new store

1. Create `src/state/<name>.ts` with `create<State>()(devtools(..., { name }))`.
2. If it holds project-bound data, register `onProjectClosed(() => reset)` and (if it has pending writes) `onBeforeProjectClose(flush)` from `state/lifecycle.ts`.
3. Export it from `state/index.ts`.
4. Do **not** import another store that (transitively) imports this one — use `getState()` from the lower store only.

### Add a domain hook

Create `src/hooks/useX.ts`, combine store actions (and the backend through stores or `@/backend`), export from `hooks/index.ts`. Components should only call the hook.

### React to a new backend event

1. Add the handler in `app/EventsBridge.tsx` (and extend `listenBackendEvents` in the bridge if the event is new — that is a bridge change).
2. Implement a store action that handles it; keep the bridge free of logic.

### Add a new domain

1. Add the id to `Domain` in `uiConfig.ts` and an entry to `DomainSidebar`.
2. Create `src/domains/<name>/<Name>Domain.tsx` using `usePanelSizes("<name>", [...])`.
3. Register it in the `DomainView` map in `app/AppLayout.tsx`.

### Add a canvas piece action

Extend the `actions` array in `domains/structure/Piece.tsx`; it feeds both the `…` dropdown and the context menu.

---

## 18. Testing and verification checklist

Automated checks (all must pass):

```bash
npm run typecheck
npm run build
```

Manual acceptance checklist (inside Tauri, ~1440×900, light and dark):

1. The four persistent layers are always visible; switching domains only replaces Layer 3.
2. Tabs persist across domain switches.
3. Clicking a file anywhere opens the editor beside the current domain.
4. The canvas never allows inline text editing; only arrow labels and layout edits are inline.
5. Typing shows `Unsaved` → `Saving…` → `Saved`, and `Saved` appears only after `file:saved`.
6. Creating a version updates the commit tree without a manual refresh.
7. The Book source canvas and export options survive an app restart (`.mosaicplus/book.json`).
8. The layout visually matches the reference screenshots in both themes.
9. All async operations show a loading state and toast feedback.
10. `grep -rn "@/backend\|@tauri-apps" src/domains src/shared` returns nothing (layer rule 1).
11. The project root opens a working canvas: pieces can be moved and connected, and the layout is still there after reopening the project.
12. The author's folders contain no JSON; canvases and book settings are only under `.mosaicplus/`, which never appears in the tree.
13. Renaming a folder that has canvases keeps them (including nested ones); deleting it removes them.

Additional scenarios worth testing: switching canvas folders right after a drag (no lost edits), external edit of an open clean file (buffer follows disk), external edit of a dirty file (conflict modal), closing the app with unsaved typing (flush on close), invalid `.mosaicplus/book.json` (warning toast, defaults), and opening a parallel version then _Return to present_.

---

## 19. Glossary

| Term                          | Meaning                                                                                   |
| ----------------------------- | ----------------------------------------------------------------------------------------- |
| **Piece**                     | A file represented as a card on a folder's canvas                                         |
| **Canvas**                    | The per-folder arrangement of pieces, connections and view state; the project root has one too |
| **App folder (`.mosaicplus/`)** | Hidden folder at the project root with everything the app writes: canvases and book settings |
| **Version**                   | A Git commit, created manually                                                            |
| **Unversioned**               | A file with changes not yet in any version (amber dot)                                    |
| **Parallel version / folder** | A read-only checkout of a past version opened beside the present project                  |
| **HEAD**                      | The latest version of the current branch                                                  |
| **Reading order**             | The list of documents generated from a canvas graph that makes up the manuscript          |
| **Manuscript**                | The rendered concatenation of the reading order                                           |
| **Origin label / chip**       | Small marker in the manuscript showing which file a block comes from                      |
| **Ghost node**                | The dashed "Unversioned changes" node at the top of the commit tree                       |
| **Single-flight**             | A guard that lets only one save run at a time, re-running once if edits arrived meanwhile |