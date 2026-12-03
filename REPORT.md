# Books Reading Order Does Not Follow the Structure Graph

## Finding

The automatic reading order is missing because the Books domain and the Structure canvas use separate sources of truth, and the export request from Books explicitly bypasses the backend's graph-ordering path. The graph algorithm itself is implemented; it is not connected to the Books reading list.

## Evidence

- [src/state/book.ts](src/state/book.ts#L93) initializes the reading order from `book.json`. If the file is absent or invalid, the store sets `readingOrder` to an empty array instead of deriving an order from canvas metadata. Its add, remove, and move actions modify this list directly, and writes persist it back to `book.json`.
- [src/domains/book/ReadingOrder.tsx](src/domains/book/ReadingOrder.tsx#L14) renders only `useBookStore.readingOrder`. Adding a file appends it to this list; drag-and-drop manually changes its order. It does not read the Structure store.
- [src/state/structure.ts](src/state/structure.ts#L246) stores canvas connections separately as `from` and `to` paths. Project/bootstrap and external-change flows reload the book and canvas independently; there is no synchronization that derives or updates the Books list from those connections.
- [src/state/book.ts](src/state/book.ts#L194) exports with `source: { type: "explicit_order", paths: readingOrder }`. In [src-tauri/src/modules/export/order.rs](src-tauri/src/modules/export/order.rs#L38), the `ExplicitOrder` branch preserves the supplied path sequence. The configured ordering strategy is used only for the `Folder` branch, so the `Connections` ordering is never consulted for an export initiated from Books.
- The backend does already resolve a folder's graph order: [src-tauri/src/modules/export/order.rs](src-tauri/src/modules/export/order.rs#L60) uses topological ordering over canvas connections, with `(y, x, path)` as the tie-breaker. The connection schema describes arrows between pieces, and the export ordering contract says arrows mean “next.”
- Backend tests cover both behaviors: [src-tauri/src/modules/export/tests.rs](src-tauri/src/modules/export/tests.rs#L114) checks that connection arrows control order, while [src-tauri/src/modules/export/tests.rs](src-tauri/src/modules/export/tests.rs#L204) checks that explicit order is preserved. These tests pass, but do not cover integration between Structure and Books.

## Root Cause

Books treats `book.json` as the authoritative, manually maintained sequence. Structure treats canvas metadata as authoritative for graph connections. No code converts the canvas graph into `readingOrder`, and the export API selects the explicit-order mode that deliberately avoids graph resolution. As a result, a new project starts with an empty Books list and the user must add and order files manually, even if the Structure graph already expresses the intended sequence.

## Suggested Direction

Define how graph-derived order should interact with a user-curated order. If Books should always reflect the current graph, derive its list from the selected canvas and refresh it when connections change. If manual edits should remain supported, use graph order to initialize or refresh the list under an explicit policy, then preserve intentional user overrides. In either design, the Books export must not pass a stale explicit list when graph ordering is intended.

## Validation

- `cargo test --lib modules::export::tests` from `src-tauri`: passed, 15 tests.
- No application code was changed as part of this investigation.
