# Metadata Format Notes

This document records the subset of MosaicPlus metadata behavior implemented by the fixture generator. The Rust and TypeScript application code remain the source of truth.

## Loadable paths

The documented store loads Markdown files (`.md`) and two application metadata path families:

- `.mosaicplus/book.json`
- `.mosaicplus/canvases/**/.canvas.json`, where canvas folders mirror author-folder paths and hidden path components are not eligible canvas folders.

Other JSON files below `.mosaicplus` are not recognized as application data by the documented path classifier.

## Canvas JSON

The on-disk JSON shape is:

```json
{
  "schemaVersion": 1,
  "pieces": {
    "Chapter 1.md": {
      "x": 0.0,
      "y": 0.0,
      "w": 264.0,
      "h": 168.0,
      "collapsed": false
    }
  },
  "connections": [],
  "viewState": {
    "panX": 0.0,
    "panY": 0.0,
    "zoom": 1.0
  }
}
```

`folder` is inferred from the metadata file's path and is not written into the file. Piece keys and connection endpoints are paths relative to the canvas folder. A connection's `label` defaults to an empty string during deserialization when omitted.

The generated valid fixture fields reflect the supplied Rust definitions:

- `PieceLayout`: `x`, `y`, `w`, `h`, `collapsed`.
- `Connection`: `id`, `from`, `to`, optional `label`.
- `ViewState`: `panX`, `panY`, `zoom`.
- `CanvasFile`: `schemaVersion`, `pieces`, `connections`, `viewState`.

The documented validator checks finite coordinates, positive width/height, finite view state, positive zoom, unique connection IDs below `2^53`, and endpoints present in the canvas pieces. It also checks the `u64`-compatible nonnegative shape of connection IDs.

The exact `ProjectPath` parsing rules and the numeric value of `MAX_LABEL_CHARS` were not included in the supplied metadata notes. The Python checker therefore uses conservative path checks and does not claim exact equivalence for those two rules.

## `book.json`

The documented frontend schema supports:

- `version`: `1` or `2`.
- `readingOrder`: optional array of strings (legacy).
- `sourceFolder`: optional string or `null`.
- `includeToc`: optional boolean, default `true`.
- `numberChapters`: optional boolean, default `true`.

The current persisted format uses version 2 and does not write `readingOrder`. The Rust backend treats the file as text and does not parse this schema.

## Read size limit

The documented store constant is 5 MiB per loadable file. A file above that limit is treated as unsupported content for the in-memory text store; for canvas metadata this means the JSON cannot be populated as parsed canvas content. The limit is per file, not a global memory budget.

## Scan behavior relevant to fixtures

The supplied notes state that the initial scan:

- includes hidden entries;
- ignores `.git/` and `.mosaic-tmp-*`;
- does not follow symlinks;
- respects `.gitignore` during initial load;
- has no configured maximum depth;
- stores eligible content in memory after loading.

The CLI reproduces the important path layout and does not follow symlinks during its own inspection. It does not implement the complete `.gitignore` pattern engine.
