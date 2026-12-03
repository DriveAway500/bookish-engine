# Python Integration Assessment

## Executive Summary

Python can be useful to MosaicPlus in two different ways:

1. **Developer tooling**, such as corpus analysis, fixture generation, benchmarks, and exploratory prototypes. This has low product risk because Python is not shipped with the application.
2. **An optional analysis sidecar** for future features that materially benefit from Python's NLP/ML ecosystem, such as semantic manuscript search, entity tracking, terminology checks, or user-requested writing analysis.

Python is not currently needed for the app's core responsibilities. The product is a local-first Tauri desktop application with a React/TypeScript frontend and a modular Rust backend. Rust already owns in-memory project state, file persistence, Git operations, canvas validation/order, Markdown processing, and Markdown/DOCX export. Reimplementing those paths in Python would create two sources of truth and weaken portability and reliability.

**Recommendation:** begin with optional developer-only Python tools. Introduce a packaged Python-derived sidecar only for a specific user-facing capability whose value cannot be achieved cleanly with the current Rust/TypeScript stack. Keep Rust as the authority for project data, file access, and application policy.

## Current Architecture

- The frontend communicates with Rust through the typed bridge in [src/backend/commands.ts](src/backend/commands.ts) and wire types in [src/backend/types.ts](src/backend/types.ts). Tauri commands are registered in [src-tauri/src/modules/ipc/mod.rs](src-tauri/src/modules/ipc/mod.rs); the command adapters are under `src-tauri/src/modules/ipc/commands/`.
- The backend is deliberately modular and in-memory-first. [src-tauri/src/modules/project/](src-tauri/src/modules/project/) orchestrates the project, while [src-tauri/src/modules/store/](src-tauri/src/modules/store/) owns current file/canvas state and [src-tauri/src/modules/persist/](src-tauri/src/modules/persist/) serializes writes to disk.
- Markdown rendering and text helpers are already implemented in [src/lib/markdown.tsx](src/lib/markdown.tsx), [src/lib/words.ts](src/lib/words.ts), and Rust export code under `src-tauri/src/modules/export/`. The general export pipeline uses Rust libraries already declared in [src-tauri/Cargo.toml](src-tauri/Cargo.toml), including `pulldown-cmark` and `docx-rs`.
- The visible search palette in [src/shared/search/SearchPalette.tsx](src/shared/search/SearchPalette.tsx) currently searches file paths, loaded commit messages, and settings. This is a plausible future integration surface for semantic search, but is not evidence that a Python runtime is needed for ordinary search.
- The application has no Python dependency, interpreter setup, process launcher, sidecar declaration, or Python-related bundle configuration. [src-tauri/tauri.conf.json](src-tauri/tauri.conf.json) currently bundles the Tauri app and frontend assets only. The existing app also has no shell plugin configured in [src-tauri/capabilities/default.json](src-tauri/capabilities/default.json).

## Good Candidates

### 1. Developer-Only Analysis and Prototyping

**Potential locations:** a new `tools/python/` directory, with optional developer instructions in the root README or a dedicated tools README. These scripts should consume copied/exported fixtures or read-only snapshots, not mutate a live project as a second backend.

Useful tasks include:

- Analyze representative Markdown corpora to measure search/indexing quality, word-count behavior, and performance before implementing a feature.
- Generate deterministic synthetic manuscripts, canvas graphs, and edge cases for Rust or frontend tests.
- Prototype entity extraction, style metrics, semantic ranking, or import workflows against sample documents before committing to a production design.
- Compare output or migration behavior against golden fixtures when evaluating a third-party NLP/parser library.

**Advantages:** no application bundle or runtime cost; Python packages can be isolated in a developer virtual environment; the data-science ecosystem makes experiments quick; the resulting findings can guide a later Rust implementation or prove that a sidecar is justified.

**Disadvantages:** scripts are not part of the end-user workflow; they can drift from Rust behavior if they duplicate business rules; tests become harder to reproduce if package versions and fixture inputs are not pinned. Keep them out of the app's authoritative ordering, persistence, and export paths.

### 2. Optional Local NLP/ML Sidecar

This is the strongest product-level reason to add Python, if a concrete feature is approved. Candidate features include:

- **Semantic manuscript search:** retrieve relevant passages by meaning rather than filename or exact text match.
- **Character/entity continuity review:** let the author explicitly ask where a character, place, or named concept appears and inspect potentially inconsistent references across Markdown files.
- **Terminology/style checks:** user-invoked scans for selected terms, repeated phrases, readability metrics, or author-defined style rules.
- **Import assistance:** convert supported external writing formats into the app's plain Markdown files while preserving source files and presenting a preview before any changes.

**Advantages:** broad access to NLP, tokenization, embeddings, language-specific libraries, and model experimentation; can support local/offline analysis when models are bundled or explicitly installed; keeps ML dependencies out of the Rust dependency graph; model/library updates can be isolated from the Tauri core.

**Disadvantages:** substantial packaging and maintenance burden across Windows, macOS, and Linux; a Python interpreter and model files increase download size, startup time, memory use, and update complexity; native Python wheels may differ by OS/architecture; process crashes and timeouts need recovery behavior; dependency vulnerabilities require a separate update process. Bundled models may be too large, while downloading models conflicts with first-run offline expectations unless clearly optional.

### 3. Import/Conversion Jobs

Python may be useful for specialist format parsers that are unavailable or costly to implement in Rust. This should remain a narrow job API rather than a Python-owned project backend. Rust should validate the destination and file names, stage the proposed result, and ask the user to confirm before writing through the existing store/persistence path.

**Advantages:** access to mature file-format libraries and quicker support for niche formats.

**Disadvantages:** format fidelity varies; conversion may silently lose structure; imported content must be sanitized and previewed; handing paths directly to a sidecar risks bypassing project path validation and in-memory state.

## Poor Fits for Python

- **Canvas graph validation and reading order:** these are deterministic domain rules already implemented and tested in Rust under `src-tauri/src/modules/canvas/` and `src-tauri/src/modules/export/`. A Python duplicate could produce different order or validation results.
- **Project file reads/writes, autosave, conflict detection, and Git:** these must remain coordinated with the Rust in-memory store and persistence worker. A sidecar that reads or writes the project directory directly could observe stale data, bypass conflict handling, or cause watcher races.
- **Markdown and DOCX export:** the Rust export module already owns the output contract, atomic writes, warnings, and document rendering. Moving this to Python would split the format and persistence behavior without a demonstrated feature gap.
- **Basic frontend search, word counts, or metadata extraction:** these are small operations that fit the current TypeScript helpers and Rust domain. Starting Python for each query would add latency and lifecycle complexity.
- **The Tauri UI itself:** Python is not a suitable replacement for the existing React/TypeScript presentation layer.

## Recommended Integration Boundary

If a sidecar becomes justified, make Rust the only owner of project access and expose a narrow, typed request/response contract:

1. Add a Rust domain adapter such as `src-tauri/src/modules/analysis/` for request types, validation, process lifecycle, timeouts, cancellation, and response validation. It should receive immutable text snapshots from the Rust store; Python should not receive unrestricted project-root access.
2. Add a thin Tauri command in `src-tauri/src/modules/ipc/commands/` and register it in `src-tauri/src/modules/ipc/mod.rs`. Keep the command adapter free of analysis policy.
3. Add matching typed calls and DTOs in `src/backend/commands.ts` and `src/backend/types.ts`, then orchestrate calls through a hook such as `src/hooks/useWritingAnalysis.ts` and present results in an appropriate domain component. Long jobs should expose progress/cancellation rather than blocking a Tauri command indefinitely.
4. Package a standalone executable sidecar, not an assumption that end users have `python` installed. Tauri packaging would need an explicit sidecar/resource strategy in `src-tauri/tauri.conf.json` and build/release automation. Do not launch an arbitrary system Python or run user-provided shell commands from the WebView.
5. Use a versioned JSON protocol over stdin/stdout or another explicitly bounded local channel. Keep stdout reserved for protocol messages, send diagnostics to stderr, cap input/output sizes, validate every response, and define startup, timeout, cancellation, crash, and shutdown behavior.
6. Preserve offline-first and author-control principles. Analysis should be user-triggered, results should be suggestions rather than silent edits, and any remote model/service must require explicit disclosure and consent. The product must remain usable when the sidecar or model is unavailable.

The exact files above describe a future integration boundary; they do not imply that a sidecar should be added now. For a first version, keep the Python prototype under `tools/python/` and manually or automatically export non-sensitive fixtures to it.

## Trade-Off Summary

| Approach | Best use | Main benefit | Main cost | Recommendation |
|---|---|---|---|---|
| Developer-only Python tools | Experiments, fixtures, benchmarks | Fast iteration with no shipped runtime | Not available as an app feature; can duplicate rules | Good first step |
| Packaged local sidecar | NLP/ML features with meaningful user value | Python ecosystem and model flexibility | Cross-platform packaging, size, lifecycle, security | Consider only after a feature prototype proves value |
| Python embedded/in-process runtime | Tight, frequent calls into Python libraries | Avoids a separate process protocol | Native build/ABI complexity and coupled crashes | Not recommended as the initial integration |
| Reimplement existing Rust/TypeScript behavior in Python | Core storage, graph, export, UI | Little genuine advantage | Duplicate sources of truth and weakened guarantees | Avoid |

## Conclusion

Python is most valuable here as an experimentation tool and, conditionally, as an isolated local NLP/ML worker. The current modular Rust backend already has the right ownership boundaries for a sidecar: Rust can provide validated snapshots and remain responsible for persistence and IPC, while Python returns analysis results only. Start with developer-only tooling; do not add a runtime dependency until a specific offline-capable feature demonstrates enough value to justify the installer size, model distribution, and cross-platform maintenance.

No application code was changed for this assessment.
