# Mosaic Stress CLI

A standalone Python command-line utility for generating deterministic MosaicPlus test projects, injecting controlled metadata faults, and inspecting generated or existing project trees.

The tool is intended for MosaicPlus contributors and QA work. It is not part of the installed application and is not required by the Tauri build.

## Features

- Generates real project directory trees with `.mosaicplus/book.json` and mirrored `.mosaicplus/canvases/**/.canvas.json` metadata.
- Produces deterministic results from a seed.
- Generates nested, wide, document-heavy, and graph-heavy projects.
- Includes the two supplied metadata-only examples as `dogfooding` and `expanded` profiles. Referenced Markdown files are materialized with synthetic content because the uploaded ZIP files contained metadata only.
- Creates isolated malformed-canvas fixtures for parser and validation edge cases.
- Can generate frontend `book.json` corruption cases.
- Inspects directory counts, Markdown file counts, canvas sizes, nodes, connections, and metadata errors.
- Uses only the Python standard library at runtime.
- Refuses to overwrite an existing output directory and does not follow symlinks while inspecting or generating files.

## Requirements

- Python 3.11 or newer.
- Optional: Git, only when using `--git-init`.

There are no runtime third-party dependencies.

## Installation

From this directory:

```bash
python -m venv .venv
. .venv/bin/activate
python -m pip install -e .
```

The executable `mosaic-stress` will be installed into the environment. From an unpacked source directory, the included launcher can also be run without installation:

```bash
./mosaic-stress --help
```

The module form is supported as well:

```bash
python -m mosaic_stress --help
```

## Quick start

Generate a small project:

```bash
mosaic-stress generate --profile standard --seed 42 --output /tmp/mosaic-standard
```

Generate the supplied dogfooding project shape:

```bash
mosaic-stress generate --profile dogfooding --seed 42 --output /tmp/mosaic-dogfooding
```

Generate the expanded metadata sample:

```bash
mosaic-stress generate --profile expanded --seed 42 --output /tmp/mosaic-expanded
```

Inspect and validate a project:

```bash
mosaic-stress inspect /tmp/mosaic-standard
mosaic-stress validate /tmp/mosaic-standard
mosaic-stress profile /tmp/mosaic-standard
```

List profiles and corruption scenarios:

```bash
mosaic-stress profiles
```

## Commands

### `generate`

Creates a new MosaicPlus project directory. The destination must not already exist. Generation takes place in a temporary sibling directory and is renamed into place only after successful completion.

```text
mosaic-stress generate --output PATH [options]
```

Options:

| Option | Description |
|---|---|
| `--output`, `-o` | Required new output directory. Existing paths are never overwritten. |
| `--profile` | Built-in profile. Default: `standard`. |
| `--seed` | Deterministic random seed. Default: `1`. |
| `--folders` | Override the profile's author-folder count. |
| `--depth` | Override maximum folder depth. Supported range: 1–128. |
| `--documents-per-folder` | Override Markdown files generated in every author folder. |
| `--document-bytes` | Exact size of each generated Markdown file. |
| `--document-style` | `plain`, `rich-markdown`, `unicode`, or `markdown-chaos`. |
| `--extra-files-per-folder` | Add non-Markdown `.txt`, `.json`, `.csv`, `.html`, and `.bin` files to each author folder. |
| `--hidden-folders` | Add hidden root folders with Markdown files but no Canvas metadata. |
| `--symlinks-per-folder` | Add relative Markdown symlinks to each visible author folder. Requires at least one Markdown document per folder. |
| `--connections` | Connection count generated for each canvas. |
| `--graph-shape` | `chain`, `star`, `branch`, `merge`, or `random`. |
| `--shape` | Directory strategy: `balanced`, `deep`, or `wide`. |
| `--corruption` | Add an isolated corrupted canvas fixture. Repeat for multiple scenarios. |
| `--no-corruptions` | Disable corruption fixtures supplied by a profile. |
| `--book-corruption` | Corrupt the root `book.json` using a frontend-schema scenario. |
| `--max-total-bytes` | Write budget. Default: 512 MiB. |
| `--max-total-files` | Estimated generated-file limit. Default: 250,000. |
| `--git-init` | Initialize a Git repository in the generated project. Requires Git. |
| `--git-commits` | Create a deterministic Git history with this many commits; implies `--git-init`. Range: 0–5,000. |
| `--json` | Print a machine-readable generation summary. |
| `--log-level` | `DEBUG`, `INFO`, `WARNING`, or `ERROR`. |
| `--log-file` | Also write logs to the supplied path. |

Examples:

```bash
# Deep tree with a fixed seed
mosaic-stress generate -o /tmp/mosaic-deep --profile deep-nesting --seed 123

# Wide tree with 2,000 sibling folders
mosaic-stress generate -o /tmp/mosaic-wide --profile wide-tree --folders 2000 --seed 123

# 20,000 Markdown files, each 8 KiB
mosaic-stress generate -o /tmp/mosaic-docs \
  --profile standard --folders 99 --depth 1 \
  --documents-per-folder 200 --document-bytes 8192

# Generate only selected canvas failures
mosaic-stress generate -o /tmp/mosaic-faults \
  --profile standard --no-corruptions \
  --corruption malformed-json \
  --corruption dangling-reference \
  --corruption duplicate-connection-id

# Markdown parser edge cases and non-Markdown filesystem entries
mosaic-stress generate -o /tmp/mosaic-markdown-chaos \
  --profile standard --document-style markdown-chaos \
  --extra-files-per-folder 4 --seed 42

# Unicode and encoding behavior
mosaic-stress generate -o /tmp/mosaic-unicode \
  --profile standard --document-style unicode --seed 42

# Hidden directories and symlinks
mosaic-stress generate -o /tmp/mosaic-filesystem-cases \
  --profile standard --hidden-folders 20 --symlinks-per-folder 2 --seed 42

# A valid metadata structure with an oversized Markdown document
mosaic-stress generate -o /tmp/mosaic-large-file \
  --profile standard --folders 0 --documents-per-folder 1 \
  --document-bytes 5242881
```

`--connections` is applied to every generated base canvas. With a large number of folders, this can multiply the generated edge count considerably. Use `--max-total-bytes` to constrain disk use and `--max-total-files` to constrain file creation. The byte budget accounts for files written by the generator, including synthetic commit snapshots; it does not account for Git's own `.git/` files when Git is initialized. Git author/committer identity and timestamps are generated locally and deterministically; global Git configuration and hooks are not used. The CLI also caps directory depth at 128, generated author folders at 100,000, connections per canvas at 1,000,000, and commit history at 5,000 commits. It caps hidden folders at 100,000 and symlinks at 100 per visible author folder, with a 100,000 total symlink limit.

### `inspect`

Scans a project without modifying it. Symlinks are counted but never followed. `.git` and `.mosaic-tmp-*` entries are skipped to match the documented initial scan behavior.

```bash
mosaic-stress inspect /path/to/project
mosaic-stress inspect /path/to/project --json > report.json
```

### `validate`

Runs the same advisory checks as `inspect` and exits with status `1` when errors are found, `0` when no errors are found, or `2` for an operational/CLI failure.

```bash
mosaic-stress validate /path/to/project
mosaic-stress validate /path/to/project --json > validation.json
```

### `profile`

Profiles Markdown file sizes, aggregate bytes, percentiles, and the largest files. It does not read document contents unless `--content-metrics` is explicitly enabled. That option counts approximate whitespace-separated words and Markdown heading levels, but never emits text excerpts.

```bash
mosaic-stress profile /path/to/project
mosaic-stress profile /path/to/project --content-metrics --top 20
mosaic-stress profile /path/to/project --content-metrics --json > corpus-report.json
```

### `profiles`

Lists built-in profiles, metadata corruption scenarios, and `book.json` corruption scenarios.

```bash
mosaic-stress profiles --json
```

## Profiles

| Profile | Purpose |
|---|---|
| `standard` | Small realistic project with nested directories and valid canvases. |
| `large-book` | Many folders and medium-sized Markdown documents. |
| `deep-nesting` | Long directory chain, capped at 128 levels. |
| `wide-tree` | Large number of sibling folders. |
| `graph-heavy` | Large canvases with dense connection sets. |
| `document-heavy` | Many larger Markdown documents. |
| `metadata-corruption` | Valid base project plus all built-in canvas corruption fixtures. |
| `everything` | Moderate combined stress corpus with corruption fixtures. |
| `dogfooding` | Metadata from `nblueprint-dogfooding.zip`, with referenced Markdown files synthesized. |
| `expanded` | Metadata from `metadata-test.zip`, with referenced Markdown files synthesized. |

## Canvas corruption fixtures

Each requested corruption is placed in its own author folder below `_stress_cases/`, with a matching canvas metadata file below `.mosaicplus/canvases/`. This isolation makes it possible to identify which fixture caused a parser or UI issue.

| Scenario | Injected condition |
|---|---|
| `malformed-json` | Truncated JSON bytes. |
| `unsupported-version` | `schemaVersion` set to `999`. |
| `missing-view-state` | Required `viewState` removed. |
| `wrong-field-type` | `pieces` replaced with an array. |
| `non-finite-number` | A piece coordinate is `NaN`. |
| `zero-size` | Piece width set to zero. |
| `invalid-zoom` | Canvas zoom set to zero. |
| `duplicate-connection-id` | Two connections use the same ID. |
| `dangling-reference` | Connection endpoint is absent from `pieces`. |
| `oversized-id` | Connection ID set to `2^53`. |
| `invalid-relative-path` | Piece path contains `..`. |
| `absolute-path` | Piece path is absolute. |
| `long-label` | Connection label contains 65,536 characters. |
| `oversized-metadata` | Valid JSON padded beyond the 5 MiB load limit. |

The extracted metadata notes mention `MAX_LABEL_CHARS` but do not provide its numeric value. Therefore, the long-label fixture is deliberately large, but the CLI does not claim that 65,536 is guaranteed to exceed the application's exact constant.

## `book.json` corruption fixtures

`book.json` is opaque text to the Rust backend and is interpreted by the frontend schema in `src/state/book.ts`.

| Scenario | Injected condition |
|---|---|
| `invalid-json` | Syntactically invalid JSON. |
| `invalid-version` | Unsupported version `999`. |
| `wrong-field-types` | Invalid field types for Zod-validated settings. |
| `legacy-v1` | Version 1 payload with the optional legacy `readingOrder` field. |

Only one root `book.json` exists per generated project, so the selected book corruption applies to that one file. Canvas corruption scenarios remain isolated and can be repeated.

## Generated project layout

The generator writes the documented paths:

```text
project/
├── document_0001.md
├── folder_00001/
│   ├── document_0001.md
│   └── ...
└── .mosaicplus/
    ├── book.json
    ├── stress-manifest.json
    └── canvases/
        ├── .canvas.json
        └── folder_00001/
            └── .canvas.json
```

The root canvas maps to `.mosaicplus/canvases/.canvas.json`. A canvas in an author folder mirrors that folder below `.mosaicplus/canvases/`. Piece paths in each canvas are relative to that canvas folder and refer to immediate children created by the generator.

The `stress-manifest.json` file is stored inside `.mosaicplus/` because it is not application metadata recognized by the documented store loader. It records profile parameters, seed, expected canvas schema version, and generator notes. The generation summary's directory count refers to author directories; `inspect` reports every traversed directory, including internal metadata directories. Non-Markdown extras and symlinks are created on disk but intentionally excluded from Canvas `pieces`, so they can exercise the distinction between scanned tree entries and loadable content. Hidden folders contain Markdown files but receive no `.canvas.json`, matching the supplied rule that canvas folders cannot contain hidden path components. Symlinks point to Markdown files in the same author folder and must not be followed by the application scan.

## Architecture and authority boundaries

- Python generates filesystem inputs and inspects generated outputs.
- The Rust backend remains authoritative for `ProjectPath`, `CanvasMeta::from_json`, canvas validation, persistence, and project loading behavior.
- The frontend remains authoritative for `book.json` Zod parsing and fallback behavior.
- The Python validator is intentionally advisory. It checks documented field shapes and common validation conditions, but it cannot reproduce Rust path semantics exactly.
- The CLI does not execute code from projects, does not repair metadata, does not modify a project passed to `inspect` or `validate`, and does not follow symlinks.

The generator does not currently drive the Tauri application or collect runtime UI metrics. Use the generated projects in the app or in an existing Rust/Playwright harness; record application load time, memory, render latency, and crashes through that harness.

## Testing the tool

From the repository root:

```bash
python -m unittest discover -s tests -v
# or
make test
```

The tests cover valid generation, the two supplied templates, corruption detection, refusal to overwrite, deterministic output from a seed, and write-budget enforcement.

## Exit codes

| Code | Meaning |
|---|---|
| `0` | Generation succeeded, inspection completed, or validation passed. |
| `1` | `validate` completed and found metadata errors. |
| `2` | Invalid arguments, unsafe destination, generation failure, or inspection failure. |
| `130` | User interruption (Ctrl+C). |

## License

MIT. The bundled JSON fixtures are derived from the metadata examples provided for this MosaicPlus development task. Synthetic Markdown bodies are generated by this tool.
