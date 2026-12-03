# Implementation Plan: Connected Reading-Flow Ordering

## Objective

Add a Books-specific reading-flow order that filters isolated canvas pieces and makes branch ordering more deliberate, while preserving the existing general export ordering modes. Reuse the current graph data and ordering infrastructure; do not replace the graph engine wholesale.

The new mode should:

- Exclude Markdown pieces with no incoming or outgoing valid connection from the primary connected reading sequence silently. Do not return an isolated-piece warning, list, count, or UI indicator.
- Preserve arrow precedence for included pieces.
- When multiple nodes are eligible, prioritize the candidate that belongs to the longer remaining forward chain, then use a defined vertical-band comparison, then X from left to right, then path as a stable final tie-breaker.
- Report branches, merges, and cycles when the generated linear order cannot unambiguously express the graph.

## Important Ordering Constraint

A topological sequence cannot put a branch node after a destination that it points to. In the example `untitled.md -> untitled2.md -> untitled-3.md` plus `untitled-2.md -> untitled-3.md`, the second branch must appear before `untitled-3.md` if that arrow is to remain a precedence constraint. A “main chain first, side branches after it” presentation is only valid when it does not violate arrows, or when branches are explicitly separated from the primary sequence. The implementation must preserve this constraint and surface the ambiguity in a warning instead of silently contradicting the graph.

## Required Code Changes

### Rust Ordering Domain

1. **`src-tauri/src/modules/export/order.rs` — add the reading-flow strategy alongside the current resolver.**
	- Keep the existing `Connections`, `Spatial`, and `Alphabetical` branches behaviorally unchanged for general exports and existing callers.
	- Add a separate reading-flow resolver/helper used only by Books. It can share node collection, edge deduplication, and topological bookkeeping with the current code, but must not change the legacy `topo` policy implicitly.
	- For the reading-flow node set, keep only Markdown canvas pieces that have at least one valid incoming or outgoing edge. Drop isolated Markdown pieces silently; do not include their paths in the report, warnings, counts, or UI.
	- For eligible nodes, compute a deterministic remaining-forward-depth score (longest valid path to a sink in the acyclic portion) and use it before spatial tie-breaks. Define vertical bands explicitly rather than comparing raw Y as an unrestricted primary key; within/equal bands, compare X ascending and then path. Document the band width/normalization rule so small coordinate differences do not unpredictably dominate.
	- Keep edge precedence absolute. If multiple branches converge, select a stable topological extension using the new score and report `Branch`/`Merge` warnings. For cycles, retain the current deterministic cycle-breaking behavior or report that a cycle was broken; do not silently imply every arrow was honored.
	- Clarify how the depth score and tie-breaks apply to multiple graph components and multiple source nodes. Tests should pin this policy.

2. **`src-tauri/src/modules/export/mod.rs` — expose a Books reading-order report and warning types.**
	- Add a domain result such as `ReadingOrderReport { paths, warnings }` and warning variants for branches/merges and cycles, or reuse `ExportWarning` where its semantics are sufficient. Isolated pieces are filtered silently and must not be represented in warnings.
	- Expose the new resolver from `order.rs` without changing the existing `resolve_order` contract used by exports.
	- Keep general export `ExportReport` and its behavior compatible. If the selected ordering mode is carried through `ExportOptions`, add a dedicated `ReadingFlow` variant without changing the meaning/default of existing variants.

### Tauri IPC and Frontend Contract

3. **`src-tauri/src/modules/ipc/commands/canvas.rs` — return paths and warnings for Books.**
	- Change the Books order query to call the reading-flow resolver and return its report, not only `Vec<ProjectPath>`.
	- Continue validating the folder and resolving against that folder's cached canvas. The command should not scan sibling folders or append Markdown files missing from this canvas.

4. **`src/backend/types.ts` — define the report and warning wire shapes.**
	- Add the TypeScript report type and tagged warning variants, including affected paths for branches/merges and cycles. Do not define an isolated-piece warning type.
	- If general export accepts the new ordering mode, extend `ExportOrdering` while leaving existing values unchanged.

5. **`src/backend/commands.ts` — type the Books query response.**
	- Change `canvasApi.readingOrder(folder)` to return the new report type.
	- Leave `exportApi.markdown` and `exportApi.docx` requests and behavior unchanged unless Books explicitly selects the new mode for its own folder export.

6. **`src-tauri/src/modules/ipc/dto.rs` — update DTOs only if ordering is sent through export options.**
	- If the new mode is only used by the dedicated Books command, no export-request DTO change is needed.
	- If Books export sends a new ordering enum value, ensure the Rust serde enum accepts it and defaults for all existing payloads remain unchanged.

7. **`src-tauri/src/modules/ipc/mod.rs` and `src-tauri/tests/fixtures/commands.ts` — keep command registration aligned.**
	- The query command already exists as `canvas_reading_order`; retain its name and invocation arguments unless the implementation intentionally changes the command contract.
	- Keep it registered in `COMMAND_NAMES` and `generate_handler!`, and mirror its invocation in the command fixture.

8. **`src-tauri/tests/fixtures/types.ts` and `src-tauri/tests/contract.rs` — verify response/warning parity.**
	- Mirror new TypeScript report/warning shapes in the contract fixture.
	- Extend contract assertions so Rust-serialized warning tags and required fields match the frontend definitions.

### Books UI and State

9. **`src/state/book.ts` — store the generated result and warnings.**
	- Store `readingOrder` from the report's `paths` and keep branch/merge/cycle warnings associated with the active `sourceFolder`.
	- Clear stale warnings when changing folders or refreshing successfully; protect against out-of-order async responses as the current order request logic does. Isolated pieces are not warnings and do not need state.
	- Continue generating the order from the active canvas, not from `book.json`'s legacy manual list. Do not write the generated path list back as a manual override.
	- Keep export options such as TOC and chapter numbering unchanged. Ensure Books export uses the same reading-flow mode as the preview, while other export callers retain the legacy ordering behavior.

10. **`src/domains/book/ReadingOrder.tsx` — render graph warnings alongside the sequence.**
	 - Do not display excluded isolated files, isolated-file counts, or isolated-file warnings. They are silently omitted from the Books sequence.
	 - Show branch/merge/cycle warnings so users understand when arrows or graph topology do not define one unambiguous linear sequence.
	 - Keep the main manuscript list restricted to the generated reading-flow paths.

11. **`src/domains/book/BookDomain.tsx` and `src/domains/book/BookActionBar.tsx` — preserve folder selection and make status visible.**
	 - Keep the existing canvas-folder selector and source selection behavior.
	 - Pass the active folder's branch/merge/cycle warnings/report to the reading-order view; avoid presenting stale warnings while another folder is loading.
	 - Disable preview/export only when there is no valid selected source or no included reading path. The presence of silently excluded isolated pieces must not disable these actions.

## Tests to Add or Update

- **`src-tauri/src/modules/export/tests.rs`**: preserve the existing legacy `Connections` tests, including the test that currently includes an isolated `island.md`. Add tests for the new reading-flow mode proving isolated nodes are excluded silently (no warning or isolated list), a connected chain is unchanged, and the test-1 shape orders the main chain without the isolated `untitled-2.md`.
- Add deterministic tests for long-vs-short eligible paths, vertical-band grouping, left-to-right X tie-break, path fallback, disconnected components, branches/merges, duplicate edges, and cycles. Explicitly test that a branch pointing to a shared destination is not placed after that destination if arrow precedence is retained.
- **`src-tauri/tests/contract.rs`**: assert the serialized report and each branch/merge/cycle warning variant match `tests/fixtures/types.ts`; verify no isolated-piece warning is emitted or declared. Retain the existing command registration/signature checks.
- **Frontend validation**: run `npm run typecheck` and `npm run lint`. If automated UI/store tests are added later, cover warning state reset when switching canvas folders and confirm isolated files do not appear in the sequence or warning UI.

## Compatibility Boundary

The key compatibility rule is to make the new behavior opt-in for Books. Existing general exports using `ExportOrdering::Connections` must continue to include all Markdown pieces and use their current deterministic `(y, x, path)` topological tie-break. Books alone should request the new reading-flow policy, and any API or DTO extension must preserve the behavior of old payloads and existing export modes.
