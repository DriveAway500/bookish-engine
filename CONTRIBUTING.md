## Contributing

Contributions are welcome. Pull requests should be focused, well-documented, and consistent with the project's existing architecture and design principles.

Before submitting a pull request:

1. Review the relevant technical documentation in `Blueprint/`.
2. Preserve established architectural boundaries and responsibilities:
   - Rust owns project state, graph ordering, persistence, Git integration, and export operations.
   - The frontend handles presentation and user interaction without duplicating backend responsibilities.
   - Domain components must not access Tauri APIs or the backend bridge directly. Use the established frontend integration layers.
3. Include appropriate tests for behavioral changes. Backend changes should be covered by Rust tests, while IPC changes should include updated TypeScript contract fixtures where applicable.
4. Run the frontend typecheck and relevant Rust tests.
5. Describe the purpose of your changes, their implementation, and any relevant testing limitations in your pull request.

### AI-Assisted Contributions

AI-assisted contributions are welcome. However, the contributor submitting the pull request is fully responsible for the resulting code, regardless of how it was produced.

AI-generated code must be reviewed, understood, and tested before submission. In particular:

- Follow the architectural decisions, behavioral requirements, and implementation specifications documented in `Blueprint/`.
- Preserve existing module boundaries, data ownership, and communication contracts.
- Avoid introducing unnecessary abstractions, dependencies, or duplicated implementations.
- Add or update tests covering the modified behavior whenever practical.
- Run the relevant frontend checks and Rust tests before submitting.

Do not submit unreviewed generated code, unverified changes, or implementations that contradict the project's specifications.

### Technical Discussions

For questions, architectural discussions, implementation proposals, or other code-related topics, join the [MosaicPlus Discord server](https://discord.gg/n9D99sxNcJ).

Technical discussions are welcome before opening an issue or submitting a pull request.

### Areas Where Contributions Are Welcome

The following areas are particularly open to improvement:

- Canvas interactions, usability, and accessibility.
- Git history, synchronization, and conflict handling.
- Manuscript ordering and export behavior.
- Markdown editor functionality.
- Cross-platform compatibility, builds, and packaging.
- End-to-end, integration, and contract testing.
- Developer-only testing fixtures and corpus tooling.

### Developer Tooling

Developer-only Python tooling is documented in `PYTHON_TOOLS.md`.

Python is not part of the MosaicPlus runtime. It may be used for development, testing, and maintenance tasks, but must not become an alternative implementation of core application responsibilities such as project management, Git operations, canvas behavior, or document export.