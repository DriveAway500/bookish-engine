# Books Graph Ordering Investigation

## Summary

The order currently generated for Books is a topological ordering of every Markdown piece in the selected canvas, not a traversal limited to pieces connected by arrows. The updated test project confirms the reported symptom: a piece with no incoming or outgoing connection appears in the book. This is caused by the resolver including all Markdown entries from the canvas `pieces` map and treating every zero-indegree node as eligible.

## Findings in the Supplied Test Project

Project inspected: `/home/polishtp/mosaic-testing/test-1`.

- `book.json` selects the `new-folder` canvas.
- `new-folder/new-folder.json` contains four Markdown pieces and three saved connections:
	- `untitled.md -> untitled2.md` (duplicated twice; one edge has the label `test`).
	- `untitled2.md -> untitled-3.md`.
- `untitled-2.md` is present in the canvas `pieces` map but appears in neither the `from` nor `to` endpoint of any connection. It is the genuinely disconnected piece in this test project.
- The current canvas Y positions are `untitled-2.md` -149, `untitled.md` 74, `untitled2.md` 272, and `untitled-3.md` 573.
- Given the current resolver, the sequence is `untitled-2.md`, `untitled.md`, `untitled2.md`, `untitled-3.md`. Initially both `untitled-2.md` and `untitled.md` have indegree zero; the disconnected piece is selected first because its Y position is smaller. The connected chain then follows its arrows. This directly reproduces the reported unconnected-file symptom.
- There are three saved connections but only two unique `(from, to)` pairs. The duplicate `untitled.md -> untitled2.md` edge is deduplicated by the backend and does not cause the disconnected piece to appear.
- The folder contains the same four Markdown files represented in `pieces`; the disconnected file is not being discovered by scanning the directory and appended afterward. It is included because it is explicitly a canvas piece, even though no edge references it.

## Code-Level Causes

1. **Every Markdown canvas piece is included, including isolated pieces.** [src-tauri/src/modules/export/order.rs](src-tauri/src/modules/export/order.rs) builds its node list from every Markdown entry in `meta.pieces`, without requiring an incident edge or reachability from a chosen start node. In `topo`, every node with indegree zero is inserted into `ready`, and the loop continues until `remaining` is empty. A piece with no incoming or outgoing edges has indegree zero and is therefore emitted. This is exactly why `untitled-2.md` appears in the updated test project.

2. **The algorithm promises a total ordering of a graph, not traversal of one path.** [src-tauri/src/modules/export/order.rs](src-tauri/src/modules/export/order.rs) uses Kahn's topological sort. An arrow means “must precede,” not “the next and only reading item.” Branches, merges, and disconnected nodes are all allowed. When multiple nodes are currently eligible, ordering falls back to `(y, x, path)`, so canvas position decides their relative order. In the supplied graph, the disconnected `untitled-2.md` starts eligible alongside `untitled.md` and wins the first tie by Y position.

3. **The selected output is not validated as one connected chain.** The canvas schema validates that connection endpoints exist, but it does not require every piece to have an incident edge or be reachable from a chosen start node. The current supplied canvas is a connected three-piece chain plus one isolated piece. Since there is no chain-membership or reachability filter, the resolver includes both components.

4. **Disconnected-node inclusion is explicitly covered by a current test.** [src-tauri/src/modules/export/tests.rs](src-tauri/src/modules/export/tests.rs) has `disconnected_components_and_branches_are_deterministic`; it creates an `island.md` with no connections and asserts that it remains in the output order. The behavior of truly unconnected files is therefore intentional in the current implementation, not a regression in the new Books selector.

5. **Cycle warnings are discarded by the Books order query.** [src-tauri/src/modules/ipc/commands/canvas.rs](src-tauri/src/modules/ipc/commands/canvas.rs) calls the shared resolver but ignores its warnings. For a cycle, the resolver cuts the cycle at a position-selected node and continues; Books receives only the resulting path list and cannot tell the user that some arrows could not be honored. This does not explain the supplied sample, which contains no cycle, but can cause additional apparently incorrect ordering in other graphs.

## Data-Path Checks

- [src/state/book.ts](src/state/book.ts) requests `canvasApi.readingOrder(sourceFolder)` and uses the returned paths for Books. Export uses the folder source with `ordering: "connections"`, so it invokes the same graph-ordering strategy rather than a separately maintained manual list.
- [src-tauri/src/modules/ipc/commands/canvas.rs](src-tauri/src/modules/ipc/commands/canvas.rs) validates the folder path and asks the current project state to resolve that folder's canvas.
- [src-tauri/src/modules/canvas/schema.rs](src-tauri/src/modules/canvas/schema.rs) anchors canvas metadata's folder-relative piece and connection paths to the selected folder when loading. The supplied metadata uses the expected relative filenames; path anchoring does not create the disconnected piece or add a connection for it.
- The resolver reads only Markdown pieces listed in that canvas's `pieces` map. It does not scan the folder and append Markdown files missing from canvas metadata.

## Product Decision Needed

The application needs a precise definition of a “reading sequence” when a canvas is not a single chain. If Books should read only a connected path, define a start node and traversal policy, then decide whether branches/merges are rejected, require user choice, or choose one outgoing edge. Also decide whether isolated pieces should be excluded, surfaced as warnings, or included as a separate component. Under a chain-only policy, `untitled-2.md` should be excluded because it has no incident edges; under the current all-pieces topological policy, its inclusion is expected behavior.

## Conclusion

The primary confirmed cause is a mismatch between the intended UX (a linear reading path following graph connections) and the implemented graph contract (include all canvas pieces and produce a deterministic topological ordering). In the current supplied project, `untitled-2.md` is genuinely disconnected but appears because it is in `pieces`, has zero indegree, and the algorithm outputs every node. Its smaller Y coordinate makes it the first item. This is consistent with the resolver's existing test that intentionally includes an isolated `island.md`; if Books should omit such files, the ordering policy or its tests must change to filter by connectivity/reachability.
