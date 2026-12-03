# Mosaic UI corrections

Replace the corresponding frontend files with the files in this directory.

## Applied

- Prevented canvas background handling from reacting to toolbar, minimap, connection and label interactions, including accidental file drops onto canvas controls.
- Made folder breadcrumbs navigable and marked the current folder.
- Added connection hover/focus feedback, arrow double-click editing, context actions and screen-consistent arrowheads.
- Added Escape handling and prevented browser defaults when deleting a selected connection.
- Clear connection selection when selecting a piece.
- Added zoom limits to the toolbar, disabled controls at the limits and a 100% reset action.
- Added retry for canvas loading errors and corrected the empty-canvas message.
- Prevented the Add piece action from appearing when no canvas is loaded.
- Added initial fit when the persisted view is untouched and content is outside the initial viewport.
- Made the minimap clickable and keyboard-operable.
- Added Space-pan cursor feedback and corrected observer/wheel setup when an empty canvas gains its first piece.
- Improved piece keyboard selection/movement, preview loading state, duplicate-title handling and path tooltip.
- Improved folder filtering, tree keyboard navigation and ARIA attributes; exposed row actions through a keyboard-accessible menu.
- Added full-path deletion confirmation and an external-file affordance in the tree.
- Improved connection routing based on relative rectangle separation.
- Memoized piece rectangles used by bounds and minimap rendering.

## Intentionally not changed

- `StructureDomain.tsx` is included unchanged. Replacing `tree.length > 0` requires a real loaded/hydrated flag from the project store; that store was not provided, so no guessed state field was introduced.
- The `130` / `19` drop offsets remain unchanged. Their replacement depends on the actual default piece dimensions set in the canvas creation action/store, which were not provided.
- The Move dialog remains path-based. The `useFileOps().move` contract was not provided, so a folder picker could otherwise produce an invalid destination.
- The high-effort drag rendering refactor, optional snap-to-grid and optional tree drag-to-move were not attempted.
- Contrast certification and responsive panel collapsing require theme/style and panel configuration context not included with these files.

## Validation

All seven TS/TSX files passed TSX syntax transpilation and an isolated TypeScript check with temporary declarations for the missing application modules. This is not a full application build: the project state, hooks, UI primitives and build configuration were not included in the upload.
