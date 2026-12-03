# Python Developer Tools for MosaicPlus

## Purpose

This document proposes optional Python tools that can make MosaicPlus development and QA faster. These tools are for contributors, not part of the installed application. The current product is a React/TypeScript + Rust/Tauri app; Rust remains authoritative for project state, file writes, graph ordering, Git, and export behavior.

The most useful tools inspect fixtures, generate test inputs, summarize test runs, or benchmark representative projects. They should not become a second implementation of application rules or write directly into a user's active project.

## Recommended Location and Conventions

- Place scripts under `tools/python/`, grouped by purpose (for example `tools/python/qa/`, `tools/python/fixtures/`, `tools/python/benchmarks/`).
- Keep runtime dependencies to the Python standard library where practical. If third-party packages are needed, declare pinned development-only dependencies in a dedicated `requirements-dev.txt` or `pyproject.toml` extra; do not add them to the Tauri app bundle.
- Make scripts read-only by default. Write generated data only into an explicit output directory such as a temporary directory or `src-tauri/tests/fixtures/generated/`.
- Accept paths and options as command-line arguments, return nonzero exit codes on validation failures, and emit machine-readable JSON when another tool needs to consume results.
- Run Rust/TypeScript implementations as the source of truth. Python should prepare inputs or analyze outputs rather than silently duplicating the domain algorithm.

## High-Value Tool Ideas

### 1. Canvas Metadata QA and Graph Fixture Generator

**Suggested script:** `tools/python/qa/canvas_report.py` and `tools/python/fixtures/generate_canvas_cases.py`.

The QA command would scan a copy of a project or a specified canvas folder, parse its `<folder>/<folder>.json` metadata, and report likely authoring/test issues: missing piece files, Markdown files absent from `pieces`, dangling or duplicate connections, isolated pieces, cycles, branches, merges, and suspiciously large or non-finite layout values. The generator would create small deterministic canvas fixtures for chains, isolated nodes, branches, merges, duplicate edges, cycles, and multiple components.

**Advantages:** makes real-project debugging reproducible; helps contributors understand graph edge cases quickly; supplies compact fixtures to Rust tests; can validate user-supplied test projects without changing them.

**Disadvantages:** if Python independently decides which graph structures are valid, its results can disagree with Rust. Treat diagnostics as advisory and compare expected order/warnings through the Rust test/API, not a second Python topological sort. Avoid writing or repairing project metadata automatically.

**Integration:** consume JSON plus directory listings read-only. For authoritative order, run a focused Rust test or a future debug command and compare its output with the fixture's expected result. The current Rust graph and export tests live under `src-tauri/src/modules/export/tests.rs`.

### 2. Synthetic Project and Corpus Builder

**Suggested script:** `tools/python/fixtures/create_sample_project.py`.

Generate temporary MosaicPlus project trees at configurable sizes: number of Markdown files, nested canvas folders, graph shape, document length, and Git history size. Include reproducible seeds and named scenarios (small novel, large worldbuilding project, deeply nested folders, malformed metadata test corpus).

**Advantages:** gives developers repeatable data for manual UI testing, profiling, and end-to-end testing; avoids hand-editing large collections of Markdown and JSON; makes regressions easier to reproduce by recording the generator arguments/seed.

**Disadvantages:** a generator can accidentally produce unrealistic projects or invalid metadata. Keep valid-project generation separate from intentionally malformed fixtures and validate valid output with Rust before using it. Generated files should never target a user's source project by default.

**Integration:** create projects only in a temporary or explicitly supplied destination. Optionally invoke `cargo test` or the Tauri app's existing test harness after generation; do not have Python emulate the Rust persistence worker or Git semantics.

### 3. Development Test Orchestrator and Failure Summary

**Suggested script:** `tools/python/qa/dev_check.py`.

Provide a single contributor command that runs selected existing checks from the repository root, for example frontend lint/typecheck and Rust library, IPC contract, or end-to-end tests. Capture each command's exit code and duration, preserve full logs, and print a concise summary identifying the failed check and relevant log path.

**Advantages:** shortens the edit-test loop; gives contributors one predictable entry point; can support profiles such as `quick`, `backend`, and `full` without changing the app build.

**Disadvantages:** duplicates orchestration already expressible with npm/Cargo scripts and adds another tool that must remain current. It should call `npm` and `cargo` rather than parse source code or replace their test runners. A simple shell/Make target may be a better fit if only a few fixed commands are needed.

**Integration:** call the existing package scripts (`npm run lint`, `npm run typecheck`) and Cargo test targets from subprocesses. Do not mask failures; forward exit status and retain stdout/stderr logs.

### 4. Markdown Corpus Profiler

**Suggested script:** `tools/python/benchmarks/profile_project.py`.

Analyze a read-only copy of a representative project and report file count, total bytes, per-file size distribution, word-count distribution, heading counts/depth, largest files, and canvas piece/edge counts. Optionally generate anonymized synthetic data from the measurements for local performance tests.

**Advantages:** helps identify realistic performance targets for project loading, search, preview, export, and Git operations; can uncover extreme documents that hand-authored test fixtures miss.

**Disadvantages:** manuscript text is sensitive. Never upload corpus contents or include excerpts in output by default. Prefer aggregate counts, allow a synthetic mode, and make any redaction limitations explicit. Python measurements are not a substitute for profiling the Rust/React runtime itself.

**Integration:** read paths supplied by the contributor; emit aggregate JSON/CSV to an explicit output location. Use the report to construct benchmark cases, then measure the actual app or Rust code with its native tooling.

### 5. Export Artifact QA

**Suggested script:** `tools/python/qa/check_export.py`.

Inspect generated Markdown/DOCX artifacts in test output: verify the output exists and is non-empty, count headings, check chapter numbering and table-of-contents anchors, or inspect DOCX ZIP structure and required document parts. For DOCX, Python's standard `zipfile` and XML libraries can check basic package integrity without adding a heavy dependency.

**Advantages:** provides an independent artifact-level check in addition to Rust unit tests; useful when changing document templates or investigating compatibility with office applications.

**Disadvantages:** a Python checker can only validate selected structural expectations; it cannot prove that a document looks correct in Word/LibreOffice or duplicate the renderer's semantic behavior. Avoid brittle byte-for-byte DOCX comparisons because archives can contain nondeterministic metadata.

**Integration:** operate only on temporary exports generated by Rust tests or a developer-provided output path. Keep expected behavior assertions in the Rust export tests under `src-tauri/src/modules/export/tests.rs`.

### 6. Contract Fixture Drift Checker

**Suggested script:** `tools/python/qa/check_contract_fixtures.py`.

Validate that paired frontend/Rust fixture files are present, JSON fixture files parse, documented command names appear in their expected locations, and generated test fixtures are not stale. The authoritative IPC contract test is [src-tauri/tests/contract.rs](src-tauri/tests/contract.rs), which already checks command names, arguments, and type shapes.

**Advantages:** can give fast, readable diagnostics before a contributor waits for the full Rust contract test; can help maintain generated fixture files.

**Disadvantages:** source-text parsing with regular expressions is fragile and would duplicate the contract test. Keep this tool limited to file presence/basic JSON checks, or prefer improving the Rust contract test if semantic validation is required.

## Lower-Priority or Conditional Ideas

- **Markdown migration/import spike:** prototype parsing an external format and produce a preview tree for review. Only promote it to a product feature if the parser's value justifies support, licensing, security review, and round-trip tests.
- **Localization/content QA:** scan UI string catalogs or Markdown fixtures for missing translations, stale labels, or problematic terminology if the app adds localization.
- **Release bundle audit:** inspect built artifacts for expected files, accidental fixture inclusion, excessive size changes, and missing platform assets. This becomes useful when the release pipeline grows beyond the current Tauri bundle configuration.
- **Graph visualizer for bug reports:** render a supplied canvas JSON as a diagnostic image or text report for maintainers. Treat it as a support utility, not as the order resolver; Rust remains authoritative about reading order.

## Suggested First Three Tools

1. **Canvas QA report:** directly supports the app's distinctive canvas metadata and recent ordering edge cases.
2. **Synthetic project generator:** makes frontend and backend testing realistic and repeatable.
3. **Test orchestrator:** useful if contributors repeatedly run the same npm/Cargo command set; otherwise use the existing native commands directly and defer this script.

These are developer utilities only. They should not be required for `npm run build`, `cargo build`, ordinary app startup, or end-user project access.

## Security and Privacy Requirements

- Never execute commands or Python code supplied by a project file.
- Do not follow symlinks or write outside an explicit output directory when processing a project tree.
- Avoid logging manuscript contents, Git credentials, absolute paths from user reports, or other sensitive material unless the developer explicitly requests verbose output.
- Do not auto-repair canvas JSON or rewrite Markdown. Produce a report or fixture copy and let the maintainer decide what to change.
- Keep generated files out of user projects and out of Git unless they are intentionally committed test fixtures.

## Conclusion

Python can make MosaicPlus development more efficient through repeatable test data, canvas diagnostics, aggregate corpus profiling, and artifact QA. The best initial tools are small, read-only scripts that feed the existing Rust and TypeScript test/build workflows. Avoid using Python as a parallel implementation of project state, graph ordering, persistence, or export; that would add drift without a clear development benefit.
