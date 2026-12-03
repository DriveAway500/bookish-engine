# Change Plan: Generate the Book Reading Order from Structure Graphs

## Goal

In Books, automatically build the reading sequence from the graph created in Structure. A project may contain multiple nested folders, each with its own canvas and file set. Books must let the user choose which canvas graph is currently being previewed and exported.

Each selected canvas is an independent source: its sequence must contain only Markdown files represented by that canvas, ordered using its own directed connections. The project root has no canvas and must not be offered as a graph source.

## Required Code Changes

### Frontend

1. **`src/state/book.ts` — make the selected graph the source of the reading sequence.**
	- Add the active canvas folder to the Book state and add an action to select a source folder and refresh its generated order.
	- Replace the global manually composed `readingOrder` as the authoritative source with the ordered paths returned for the active canvas. Load the corresponding document contents after each source change.
	- Refresh the generated order when the selected canvas is reloaded or updated. Before requesting the order, flush pending Structure changes when the active Structure canvas is the same folder, so unsaved connection edits are included.
	- Update persistence. `book.json` currently stores one project-wide `readingOrder`, which cannot represent several independent graphs. Persist the selected folder and existing Book options instead of treating one global list as the order for every graph. Keep a backward-compatible reader for the current version-1 file so existing projects still load their options; do not silently apply its old manual order to a different canvas.
	- Ensure switching folders replaces the current generated sequence and documents rather than appending paths from the previous folder.

2. **`src/domains/book/BookDomain.tsx` — provide the graph-folder selector.**
	- Derive selectable graph folders from `useProjectStore().tree`, identifying canvas metadata with the existing `isCanvasMetadataPath` and `dirname` helpers in `src/lib/paths.ts`.
	- Exclude the project root and folders without canvas metadata. Support any number of nested folders.
	- Render a selector in the Books header and load the chosen folder's generated order. Prefer the persisted Books selection when valid; otherwise use the currently selected Structure folder when it has a canvas, then a deterministic available folder. Show an empty state when no canvas folders exist.

3. **`src/domains/book/ReadingOrder.tsx` — render the generated paths.**
	- Continue rendering the active sequence and its document metadata, but make clear which folder's graph it represents (or receive that source label from `BookDomain`).
	- Remove or demote the add-file/manual-order controls so using Books no longer requires manually assembling the sequence. If manual overrides are retained, make them an explicit opt-in and keep them scoped to the selected folder; they must not replace the default graph-derived order silently.

4. **`src/domains/book/BookActionBar.tsx` — align actions with generated ordering.**
	- Remove or revise “Order files” if graph order is authoritative. Export and preview should use the current selected graph's generated sequence and remain unavailable when no graph is selected or its sequence is empty.

5. **`src/backend/commands.ts` — expose a graph-order query in the frontend bridge.**
	- Add a `canvasApi` method that invokes a new backend command with a folder path and returns its ordered Markdown paths. Keep the existing export methods for writing Markdown/DOCX output.

### Tauri Backend and IPC Contract

6. **`src-tauri/src/modules/ipc/commands/canvas.rs` — implement the read-only order command.**
	- Add a command such as `canvas_reading_order(folder)` that validates the folder path, accesses the current project state, and returns the ordered paths for that folder's canvas.
	- Reuse the existing export ordering implementation with `ExportSource::Folder` and `ExportOrdering::Connections`; do not implement a second topological-sort algorithm in TypeScript. Return only the sequence needed by Books (or define a small response DTO if warnings need to be displayed).

7. **`src-tauri/src/modules/ipc/mod.rs` — register the new command.**
	- Add it to both `COMMAND_NAMES` and `generate_handler!` so it is available through Tauri and covered by the existing registry contract.

8. **`src-tauri/tests/fixtures/commands.ts` — mirror the frontend bridge call.**
	- Add the matching `invokeBackend` call and argument shape. The existing contract test compares frontend invocations with registered Rust command names and signatures; keeping this fixture synchronized verifies the IPC boundary.

## Tests to Add or Extend

- **`src-tauri/src/modules/export/tests.rs`**: retain the existing graph ordering tests and add coverage proving two canvas folders resolve independently, only the selected folder's Markdown pieces are returned, and each sequence follows that canvas's own connections. Cover disconnected nodes and cycles if the command response exposes those outcomes.
- **`src-tauri/tests/e2e.rs`**: extend the project workflow only if needed to verify the selected folder can be resolved through the project state and that exports use that folder's graph rather than another folder's metadata.
- **`src-tauri/tests/contract.rs`**: normally no source change is needed; its existing command-contract test will pick up the new invocation from `tests/fixtures/commands.ts` and validate its Rust registration/signature. Modify this test only if additional response-shape assertions are introduced.
- There is currently no frontend test runner in `package.json`. At minimum, validate the UI/store changes with `npm run typecheck` and `npm run lint`; consider adding a frontend test setup separately if automated component/store tests are required.

## Existing Files to Reuse, Not Rewrite

- **`src-tauri/src/modules/export/order.rs`** already resolves `ExportSource::Folder` using canvas connections, with deterministic positional tie-breaking and cycle warnings. The new query command should call this implementation; a second ordering algorithm is unnecessary unless the desired ordering semantics change.
- **`src-tauri/src/modules/export/mod.rs`** already exposes `resolve_order` and defines the folder source and `Connections` ordering used by that implementation.
- **`src/lib/paths.ts`** already provides `isCanvasMetadataPath`, `dirname`, and the convention that the project root has no canvas. Reuse these helpers to discover folders in the project tree.
- **`src/domains/book/Manuscript.tsx`** and **`src/domains/book/ExportModal.tsx`** already consume the Book store's `readingOrder`/count. They should continue to reflect the active generated order; they need changes only if the Book state API or empty-state/source display requires it.

## Expected Data Flow

`Project tree -> canvas-folder selector -> selected folder -> Tauri canvas_reading_order -> existing connection resolver -> Book store -> ReadingOrder / Manuscript / export`

This keeps per-folder graphs independent, reuses the backend's established ordering semantics, and makes the selected graph the single source for the currently displayed and exported sequence.
