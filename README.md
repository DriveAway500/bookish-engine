# MosaicPlus — Frontend

React 18 + TypeScript + Vite · Zustand · Radix + Tailwind · react-resizable-panels · @dnd-kit · CodeMirror 6 · zod · sonner.

```bash
npm install
npm run dev        # Vite (the Tauri shell loads http://localhost:1420)
npm run typecheck && npm run lint && npm run build
```
`src/backend/` is the typed Tauri bridge and is **not modified**. Plugins used outside the bridge: `@tauri-apps/plugin-dialog` and `@tauri-apps/plugin-opener` (register them in the Rust shell and allow them in the capabilities file).

## Layer rules (enforced by ESLint)

```
L4  shared/ui            Radix/Tailwind primitives — no domain imports
L3  domains/*, shared/*  components — may use L1 (stores), L2 (hooks), L4
L2  hooks/*              orchestrate several stores + backend
L1  state/*, platform/*  stores call the backend; EventsBridge is the only event subscriber
L0  backend/*            existing bridge
app/*                    composition root (Providers, EventsBridge, Bootstrap, AppLayout)
```
* `eslint-plugin-boundaries` encodes the table above (`eslint.config.js`); an extra `no-restricted-imports` rule blocks `@/backend` and `@tauri-apps/*` inside `domains/` and `shared/`.
* L3 gets backend **types** through `@/state` (`export type * from "@/backend/types"`).
* Stores never import each other circularly: project close is coordinated through `state/lifecycle.ts`.

## Stores (`src/state`)

| Store | Owns | Key actions |
|---|---|---|
| `projectStore` | info, tree, gitStatus, dirty, author | `open/create/clone/close`, `refreshTree/GitStatus`, `onTreeChanged/onUncommittedChanged/onDirtyChanged`, file ops. `selectUncommittedCount` is **derived** from `gitStatus`. |
| `editorStore` | tabs, buffers, savedContent, saveState (per tab) | `open/close/activate`, `setBuffer` (300 ms debounce), `flush`, `onFileSaved`, `onExternalChange`. `clean → pending → saving → clean` (only on `file:saved`) or `error`. |
| `structureStore` | selectedFolder, canvas, canvasDirty, selection, excerpts | `selectFolder` (flushes first), piece/connection CRUD, `setViewState`, `flush`. 500 ms debounce, single-flight promise guard. |
| `versionsStore` | log, selection/compare, diff, filters, stats | `loadLog/loadMore`, `selectCommit`, `setCompare`, `createCommit`, `push/pull`, `openParallel`, `restore`, `onUncommittedChanged`. |
| `bookStore` | readingOrder, draftOrder, options, docs | `load`, `enterReorder/exitReorder`, `move`, `addFile/removeFile`, `export`. Persists `book.json` (zod-validated, 400 ms debounce, serialised writes). |
| `uiConfigStore` | domain, theme, editor visibility/width, panel sizes, settings | persisted in localStorage, validated with zod on hydrate. |
| `conflictsStore` | conflicts, activePath | `push`, `resolveKeepMine/KeepDisk`, `dismiss`. |
| `noticesStore` (extra) | banner | `report(error)` — banner for IO/INVALID_PATH/GIT/EXPORT/AUTH_REQUIRED, conflict modal for CONFLICT, toast otherwise. |

## Decisions where the prompt and the reference/backend differ

* **Follows the reference screenshots**: labelled 76 px domain rail, avatar + sliders + refresh in the top bar (sync menu = send/receive/reload, with state dot), Book header with *Order files / Export / Preview*, diff tinted rows with strikethrough, sage palette (`#536F5A`) instead of indigo, serif (Lora) in canvas cards/editor/diffs.
* **Backend gaps** (documented where used): `git_commit` takes no file list → the create-version checklist is read-only; no parents in `CommitInfo` → linear graph, diff against the next log entry; no ahead/behind → "N ahead" counts local versions since last send; no author in `ProjectInfo` → settings, else latest commit author; `PieceLayout`/`Connection` have no colour/style → kept in `uiConfigStore`; no `mkdir` → "New folder" creates `<folder>/untitled.md`; parallel folder returned by `checkoutParallel` is treated as a project-relative prefix.
* `AppLayout` lives in `app/` (it composes the domains, which `shared/` may not import).
* Editor width is stored in px and converted to the percentage layout of `react-resizable-panels` (min 300 px).
* Not verified visually here (no Tauri runtime): run `npm run dev` inside the Tauri shell.

  cd MosaicPlus
  npm install
  npm run tauri android init

For Desktop development, run:
  npm run tauri dev

For Android development, run:
  npm run tauri android dev

npm install @tauri-apps/api@^2
