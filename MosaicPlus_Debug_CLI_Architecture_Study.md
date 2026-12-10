# MosaicPlus Debug CLI and Application Automation

## 1. Executive Recommendation

MosaicPlus should gain an opt-in automation mode exposed through a small developer CLI. The mode should allow a test process to interact with the **real running desktop application**, not merely call Rust domain methods.

The recommended implementation is:

- Use **WebdriverIO with its Tauri service** as the application-control and UI-automation layer.
- Add the official Tauri WebDriver plugins only to a dedicated automation build/profile.
- Pass `--debug` to the desktop process when the CLI launches it.
- Use WebDriver selectors to click, type, inspect, wait for and capture the actual React interface.
- Use the existing Tauri `invoke` commands for deterministic backend setup and assertions. Do not create a second implementation of project, file, canvas or Git operations.
- Keep the current Rust domain tests. They cover a different layer and should remain fast, independent of the desktop runtime.

This avoids building a custom socket protocol, a second backend API and a home-grown DOM automation engine. WebdriverIO already provides the missing connection between a test process and a Tauri application. Its Tauri integration also exposes Tauri API access, command mocking, and frontend/backend log capture when the corresponding plugin is installed.

The proposed CLI should initially launch and control an isolated test instance. Attaching to an arbitrary, already-running user session can be considered later; it adds process discovery, session ownership and safety problems without being necessary for the first useful version.

## 2. What Exists in the Current Repository

The following observations are based on the inspected MosaicPlus source tree.

### 2.1 Desktop application and runtime

- The desktop binary is `mosaicplus`, declared in `src-tauri/Cargo.toml`.
- `src-tauri/src/main.rs` currently calls `mosaicplus_lib::run()` directly. There is no application-level argument parser or debug-mode dispatch yet.
- Tauri is locked at `2.12.5`; the frontend uses `@tauri-apps/api` `2.12.4`.
- The application state is created in `src-tauri/src/lib.rs` and managed by Tauri. `modules::project::App` owns at most one open project per application process.
- Tauri commands are registered centrally in `src-tauri/src/modules/ipc/mod.rs`.

This is a good starting point for adding an explicit runtime flag. It is not currently a CLI: the Rust executable is only a desktop-app entry point.

### 2.2 Existing backend API

The frontend-to-Rust contract is already centralized:

- `src/backend/commands.ts` exposes typed APIs for projects, files, canvases, Git, export and assets.
- `src/backend/invoke.ts` is the single typed boundary that calls Tauri `invoke` and normalizes backend errors.
- `src-tauri/src/modules/ipc/mod.rs` maintains `COMMAND_NAMES` and the `generate_handler!` registration.
- `src-tauri/tests/contract.rs` checks the Rust wire contract against the actual frontend bridge types and command declarations.
- `src-tauri/src/modules/ipc/events.rs` forwards domain events to the frontend. `src/app/EventsBridge.tsx` is the single frontend subscriber that updates the application stores.

The automation layer should reuse these command names and payloads. A second set of commands that independently implements `project_open`, `file_write`, `canvas_save`, or Git operations would drift from this contract and introduce unnecessary maintenance.

### 2.3 Existing tests are not desktop UI tests

`src-tauri/tests/e2e.rs` runs a complete authoring journey: create a project, create canvas metadata, write files, flush persistence, commit, export, react to external filesystem changes, rename, restore and reopen.

That is valuable end-to-end **domain/backend** coverage, but it constructs `App` directly. It does not start Tauri, render React, click UI controls or verify WebView behavior.

The root `package.json` currently contains `dev`, `build`, `typecheck`, `preview` and `tauri` scripts, but no WebDriver or desktop E2E test runner. No `data-testid` attributes were found under `src/` in the inspected snapshot. Some components already have useful semantic roles and `aria-label` attributes, which can be reused as selectors where appropriate.

The existing `tools/mosaic-stress-cli` is also useful, but its README explicitly states that it generates and inspects test projects rather than driving the Tauri application or collecting runtime UI measurements. It should remain a fixture/stress-data generator, not become the UI automation transport.

### 2.4 Deterministic startup needs attention

`src/app/Bootstrap.tsx` reads the persisted `lastProjectPath` and automatically opens it during startup. `src/state/uiConfig.ts` persists UI state under the local-storage key `mosaicplus.ui`.

An automated run must not inherit a developer's previous project, selected domain, settings or layout. A test profile therefore needs to isolate **both** the backend configuration/recent-project data and the WebView's persisted frontend state. Changing only the recent-project JSON path would not be sufficient.

The backend persistence worker is asynchronous. Tests that assert on files on disk should use the existing `project_flush` operation or wait for a meaningful completion condition rather than relying on fixed sleeps.

## 3. Goals and Non-Goals

### Goals

1. Start a real MosaicPlus desktop process in an explicit automation/debug mode.
2. Interact with rendered interface elements through stable selectors.
3. Call existing backend commands when direct, deterministic setup or inspection is more appropriate than navigating the UI.
4. Observe frontend and backend logs and capture screenshots on failure.
5. Run both scripted tests and an interactive terminal session.
6. Make test runs isolated, reproducible and safe to run against disposable projects.
7. Keep all automation-only capabilities out of normal release builds.

### Non-goals for the first version

- A general-purpose remote-control interface for a user's normal production session.
- Arbitrary shell execution from the application.
- Unrestricted JavaScript evaluation in a release build.
- Replacing the current Rust unit, contract, architecture or domain E2E tests.
- Reimplementing Git, file persistence, canvas validation or project lifecycle outside the existing backend.
- Turning `mosaic-stress-cli` into a desktop automation framework.

## 4. Recommended Architecture

```text
                 Terminal / CI / test script
                            |
                            v
                    MosaicPlus CLI
                  (Node.js / TypeScript)
                            |
               launches and owns one session
                            |
                            v
                WebdriverIO Tauri Service
                  WebDriver + Tauri API
                            |
                            v
              MosaicPlus desktop process
                  launched with --debug
                      /           \
                     /             \
                    v               v
             React / WebView     Rust / Tauri IPC
             DOM interactions       |
             selectors, clicks      v
             input, screenshots  Existing commands
                                  project_*, file_*,
                                  canvas_*, git_*,
                                  export_*, asset_*
```

### 4.1 CLI implementation language

Use **Node.js/TypeScript for the first CLI implementation**.

The most important job of this CLI is to manage a WebDriver session and expose useful automation operations. WebdriverIO is already a Node.js ecosystem, so a TypeScript wrapper can use its APIs directly. A Rust CLI would need to implement or wrap a WebDriver client and would still need a JavaScript/WebdriverIO layer for the Tauri-specific test features. That split is possible, but does not provide a useful advantage for the first iteration.

Keep the CLI in a dedicated developer-tool directory, for example:

```text
tools/
└── mosaicplus-debug/
    ├── package.json
    ├── tsconfig.json
    ├── src/
    │   ├── cli.ts
    │   ├── session.ts
    │   ├── commands/
    │   ├── shell/
    │   └── output/
    └── tests/
```

It should be separate from the React application source and from the Rust domain modules. It can be published or installed as a developer tool without becoming a runtime dependency of the normal desktop app.

### 4.2 `--debug` application mode

The CLI should pass `--debug` to the desktop process when it launches the test session. WebdriverIO's Tauri service supports an `appArgs` option for passing command-line arguments to the Tauri executable.

The application should parse this flag early in `src-tauri/src/main.rs` and pass an explicit runtime option into the application builder. The flag should enable automation support only when the binary was built with the dedicated automation feature.

Recommended distinction:

- **Compile-time opt-in:** a Cargo feature such as `debug-automation`, disabled by default.
- **Runtime opt-in:** `--debug`, required to activate the automation mode in that build.

Neither a normal development build nor a release build should silently expose a control endpoint. A release build should not include the automation plugins or their permissions. A compile-time guard should prevent `debug-automation` from being enabled in a release build unless there is a deliberate, documented reason to permit it.

The current `main.rs` and `lib.rs` are the natural integration points. Domain modules should not become aware of CLI flags or WebDriver.

### 4.3 WebDriver and Tauri plugins

Use the official WebdriverIO Tauri integration:

- `@wdio/tauri-service` manages the Tauri application session.
- `tauri-plugin-wdio` provides the Tauri-specific execute API, IPC command mocking and log forwarding.
- `tauri-plugin-wdio-webdriver` provides the embedded WebDriver server when using the embedded provider.

The embedded provider is the preferred initial route because the official integration supports Windows, Linux and macOS. Driving `tauri-driver` directly through the platform's native WebDriver has narrower desktop support; the Tauri documentation notes that this direct route is limited to Windows and Linux, while the WebdriverIO service's embedded provider is the cross-platform route.

A first WebdriverIO configuration would look approximately like this:

```ts
import type { WebdriverIO.Config } from "@wdio/types";

export const config: WebdriverIO.Config = {
  runner: "local",
  specs: ["./tests/e2e/**/*.spec.ts"],
  maxInstances: 1,
  capabilities: [{ browserName: "tauri" }],
  services: [
    ["@wdio/tauri-service", {
      appBinaryPath: "./src-tauri/target/debug/mosaicplus",
      driverProvider: "embedded",
      appArgs: ["--debug"],
      captureBackendLogs: true,
      captureFrontendLogs: true,
      backendLogLevel: "debug",
      frontendLogLevel: "debug",
    }],
  ],
  framework: "mocha",
  reporters: ["spec"],
};
```

This is a configuration sketch, not a drop-in file. The exact plugin versions, Rust crate names, Tauri permissions and binary path must be validated against the versions pinned by MosaicPlus before implementation.

The official integration provides two particularly useful capabilities:

```ts
// Interact with the real rendered interface.
const structureButton = await browser.$('[data-testid="activity.structure"]');
await structureButton.click();

// Invoke an existing Tauri backend command from the application context.
const tree = await browser.tauri.execute(({ core }) => {
  return core.invoke("project_tree");
});
```

Use UI interactions for UI behavior. Use direct backend invocation for setup, deterministic state inspection and operations that are not themselves the subject of the test. For example, a test of the Structure navigation button should click the actual button; it should not directly set the Zustand domain state.

### 4.4 Stable frontend automation selectors

Introduce `data-testid` attributes only on stable, meaningful interaction points. Suggested initial IDs:

| Area | Example selector |
|---|---|
| Project picker | `project.open`, `project.create`, `project.recent-item` |
| Activity Bar | `activity.structure`, `activity.versions`, `activity.preview`, `activity.settings`, `activity.profile` |
| Titlebar | `titlebar.project-selector`, `titlebar.search`, `titlebar.minimize`, `titlebar.maximize`, `titlebar.close` |
| File tree | `file-tree.root`, `file-tree.item`, `file-tree.create`, `file-tree.rename`, `file-tree.delete` |
| Canvas | `canvas.root`, `canvas.piece`, `canvas.connection`, `canvas.zoom-in`, `canvas.zoom-out` |
| Editor | `editor.root`, `editor.content`, `editor.preview`, `editor.close-tab` |
| Versions | `versions.commit`, `versions.commit-item`, `versions.restore` |
| Settings | `settings.root`, `settings.search`, `settings.section` |

Prefer accessible roles and `aria-label` for naturally semantic controls. Use `data-testid` where a component does not have a reliable accessible name or where a selector should survive copy changes and styling refactors. Avoid CSS utility classes, generated DOM positions, icon names and visible text as the primary test contract.

The IDs should be treated as a small test-facing interface: stable enough for automation, but not a promise that every internal component must expose its implementation details.

### 4.5 Backend command access

Do not create parallel CLI implementations for operations already exposed by `src/backend/commands.ts` and the Tauri command registry.

The CLI should expose a curated wrapper over the existing command surface, for example:

```text
backend project.open <absolute-path>
backend project.close
backend project.flush
backend project.tree
backend file.read <project-path>
backend file.write <project-path> --content <text>
backend canvas.load <folder>
backend git.status
backend git.log [--limit N]
backend export.markdown --folder <folder> --output <absolute-path>
```

The wrapper should validate arguments and serialize results as JSON when requested. It should use the existing command names and payload shapes from the frontend bridge. It should not introduce a raw, unrestricted `invoke <any-string>` command as the only interface. A narrow, explicit mapping is easier to document, audit and keep compatible with the current IPC contract.

For a small number of tests that genuinely need to inspect a Tauri command directly, WebdriverIO's Tauri execute API can invoke the existing command. The same integration also supports mocking commands for tests that intentionally isolate frontend behavior.

### 4.6 Interactive and scripted use

The CLI should support both a persistent interactive session and non-interactive test execution.

Illustrative interactive session:

```text
$ mosaicplus-cli --debug --profile ./target/mpx-test-profile

MosaicPlus debug session
Application: ./src-tauri/target/debug/mosaicplus
Session: ready
Type 'help' for commands.

mpx> app status --json
mpx> ui click activity.structure
mpx> ui click project.open
mpx> ui type project.path --text /tmp/mosaicplus-fixture
mpx> ui click project.open-confirm
mpx> backend project.tree --json
mpx> ui screenshot --output ./artifacts/structure.png
mpx> exit
```

Illustrative non-interactive execution:

```bash
mosaicplus-cli --debug --script ./tests/scenarios/open-project.ts
mosaicplus-cli test --spec ./tests/e2e/project-lifecycle.spec.ts
```

The interactive mode should keep one WebDriver session alive. Starting and stopping the application for every individual command would be slow and would lose important UI state between actions.

Recommended command groups:

| Command group | Purpose |
|---|---|
| `app` | Readiness, version, window/session state, shutdown |
| `ui` | Find, click, type, select, wait, inspect text/visibility, screenshot |
| `backend` | Curated calls to existing Tauri commands |
| `events` | Subscribe to and print selected backend events |
| `logs` | Follow frontend/backend logs and report errors |
| `test` | Execute E2E specifications and return a meaningful exit code |

`--json` should produce machine-readable output. Human-readable progress belongs on standard output in interactive mode; diagnostics should go to standard error where practical. A failed assertion, missing element, timeout or application crash must result in a non-zero process exit code.

## 5. Isolation, Timing and State Management

A reliable automation run needs a disposable environment.

### 5.1 Test profile

Add a test profile option such as:

```bash
mosaicplus-cli --debug --profile ./target/mosaicplus-test-profile
```

The profile must isolate:

- the backend configuration directory and recent-project list;
- the WebView's local storage and other frontend persisted state;
- test project directories and generated export files;
- logs, screenshots and other run artifacts.

A separate `lastProjectPath` namespace or a clean local-storage state is required. The current `Bootstrap` automatically restores the last project, so a test must not open a developer's real project by accident.

The exact mechanism for selecting a WebView data directory should be tested with the current Tauri version. Do not assume that redirecting `app_config_dir()` also isolates WebView local storage.

### 5.2 One application process per isolated session

The backend `App` owns at most one current project. The first implementation should use one application process per test worker/session, with a unique profile and project fixture per process.

Do not run multiple tests concurrently against the same app instance or project directory. Parallel execution can be added later with one app process, profile, port and fixture directory per worker.

### 5.3 Wait for conditions, not fixed delays

The application has asynchronous persistence and background tasks. Automation should wait for observable conditions:

- a target element becomes displayed;
- a project picker disappears and the workspace appears;
- a file tree item appears;
- an editor tab becomes active;
- a dirty counter reaches the expected value;
- a backend event is received;
- `project_flush` completes before a disk assertion.

Avoid `sleep(1000)` as the main synchronization mechanism. Fixed sleeps produce slow and flaky tests.

## 6. Security Model

The debug interface is a privileged control surface. It can interact with project files, trigger Git operations and change application state. It should be treated as development/test infrastructure, not as a normal production feature.

Required boundaries:

1. **Opt-in build:** automation plugins are excluded from the default and release builds.
2. **Opt-in runtime:** the app requires `--debug` before activating automation behavior.
3. **Debug-only capabilities:** the `wdio` permissions belong in an automation-specific capability/configuration, not the normal `default` capability used by production windows.
4. **No open network listener:** use the embedded test driver managed by the test process. If a future remote-control transport is added, bind only to loopback/local IPC, authenticate sessions and publish no reusable unauthenticated port.
5. **No arbitrary shell command:** do not expose `std::process::Command`, shell execution or arbitrary filesystem paths through the debug CLI.
6. **Constrain writes:** mutating operations should target a disposable test project/profile. Destructive commands such as delete, restore, push and pull should be explicit and logged.
7. **No production JS evaluation:** the Tauri execute facility is powerful. It must not be registered or permissioned in release builds.
8. **Session cleanup:** on normal exit or test failure, close the project cleanly, flush pending writes, terminate the app and remove temporary profile data only when the CLI owns that data.

The normal application already has a Tauri capability file at `src-tauri/capabilities/default.json`. Do not simply add the WebDriver permission to that production capability. Use a dedicated automation configuration/capability path and verify the generated permission schema for the selected plugin versions.

## 7. Logging and Diagnostics

The Tauri integration can forward frontend and backend logs to the WebdriverIO test process. Enable both capture options in automated runs and store output alongside screenshots and test results.

MosaicPlus already uses `tracing` macros in backend modules, but the inspected source did not show a `tracing_subscriber` initialization. Validate the actual backend log pipeline during the initial spike; if logs are not emitted at the desired levels, add an explicit subscriber/formatter in the debug build rather than assuming that the existing macros are already visible.

Every failed E2E test should ideally retain:

- the failing test name and step;
- the WebDriver error and selector;
- the current page/DOM snapshot or relevant element details;
- a screenshot;
- frontend console errors;
- backend logs;
- the test profile/project path;
- the last relevant backend events.

Avoid dumping full project contents or secrets into CI logs. The test runner should redact credentials and remote URLs where practical.

## 8. Test Strategy

The new CLI should extend, not replace, the current test layers.

| Layer | What it verifies | Existing or proposed |
|---|---|---|
| Rust unit tests | Path validation, store behavior, persistence, canvas and Git domain logic | Existing |
| Rust contract tests | Rust/TypeScript IPC shape and command registration | Existing |
| Rust domain E2E | Complete project lifecycle without a Tauri window | Existing `src-tauri/tests/e2e.rs` |
| Frontend component/renderer tests | React behavior with controlled/mocked backend responses | Proposed; may run in browser mode |
| Desktop E2E | Real Tauri process, WebView, DOM interactions and backend integration | Proposed WebdriverIO suite |
| Stress fixtures | Large/malformed project structures and metadata | Existing `mosaic-stress-cli`; feed its output into desktop E2E |

A first desktop smoke test should cover only a short, high-value path:

1. Start an isolated app with `--debug`.
2. Wait for the project picker to become ready.
3. Create or open a temporary project through the real UI.
4. Verify the workspace and Activity Bar render.
5. Create a Markdown file through the UI.
6. Open it, edit content, wait for the saved state and flush.
7. Verify the file through a backend read and, separately, from disk after flush.
8. Close the project cleanly and confirm the app exits without a persistence error.

After this is stable, add separate suites for Structure canvas interactions, Preview/export, Versions/Git, Settings persistence, conflict handling and window controls.

Use direct backend commands to set up fixtures when UI setup itself is not under test. Use real UI actions for the feature being tested. For example, a test of the file-create dialog must operate the dialog; a test of export ordering can construct a known canvas through the backend and then verify the Preview/export UI.

## 9. Implementation Plan

### Phase 0 — Compatibility spike

Before changing the main application architecture:

1. Add WebdriverIO and the Tauri service in a temporary branch or isolated tooling directory.
2. Verify the selected `tauri-plugin-wdio` and `tauri-plugin-wdio-webdriver` versions against the locked Tauri `2.12.5` and the crate's declared Rust MSRV (`1.85`). Do not assume the newest plugin/driver versions fit the current toolchain.
3. Build the existing debug app and open it through the embedded provider on the primary Linux development environment.
4. Run one test that finds a visible React element, clicks it and captures a screenshot.
5. Run a second test that invokes `project_recent_list` through the Tauri execute API.
6. Verify frontend and backend log capture.

The spike should answer compatibility and platform questions before the project commits to new runtime dependencies.

### Phase 1 — Debug-only application integration

- Add an explicit `debug-automation` Cargo feature, disabled by default.
- Add runtime argument parsing for `--debug` in `src-tauri/src/main.rs`.
- Register the WebdriverIO plugins only in the automation build and only activate the automation mode when `--debug` is present.
- Add a debug-specific Tauri capability/configuration. Keep the production `default.json` free of WebDriver permissions.
- Add a deterministic test-profile mechanism for both backend config and WebView storage.
- Add a readiness signal that the test runner can wait for without arbitrary sleeps.

### Phase 2 — Frontend selector contract

- Add stable `data-testid` attributes to high-value interactive controls.
- Prefer existing accessible names and roles when they are already stable.
- Add a small selector convention document and tests for critical test IDs.
- Do not expose Zustand stores as a general debugging API. Store access would bypass the same user-facing actions that UI tests need to validate.

### Phase 3 — CLI shell and runner

- Implement the TypeScript CLI under `tools/mosaicplus-debug/`.
- Add an interactive mode that owns one application/WebDriver session.
- Add script mode for CI and repeatable regression scenarios.
- Add JSON output, configurable timeouts, screenshot paths and useful exit codes.
- Add `npm` scripts such as `test:e2e` and `test:e2e:smoke` that invoke the CLI/WDIO runner.

### Phase 4 — Regression suite

- Add the project-picker and basic authoring smoke test.
- Add one suite per major domain: Structure, Versions and Preview.
- Add failure artifacts and log capture.
- Feed generated stress projects from `mosaic-stress-cli` into selected loading/validation tests.
- Keep existing Rust tests as the primary fast feedback for domain correctness.

### Phase 5 — Release hardening

- Verify that a normal release binary does not register automation plugins or expose automation permissions.
- Verify that `--debug` is rejected or ignored safely in a release binary without the automation feature.
- Test cleanup after normal exit, assertion failure and forced process termination.
- Validate Windows, Linux and macOS behavior if those platforms are release targets.

## 10. Acceptance Criteria

The first usable implementation is complete when:

- `mosaicplus-cli --debug` launches a separate, isolated test instance and establishes one automation session.
- The CLI can locate, click, type into, inspect and wait for real rendered UI elements.
- The CLI can call a curated set of existing backend commands and return structured results.
- A test can observe relevant UI state and backend outcomes in one session.
- Frontend/backend logs and screenshots are collected when a test fails.
- Test runs do not read or modify the user's regular MosaicPlus profile or project.
- The application shuts down cleanly and flushes writes when the session ends.
- The default/release application does not expose the automation plugins, permissions or JavaScript execution interface.
- Existing Rust tests and IPC contract tests continue to pass without depending on WebDriver.

## 11. Alternatives Considered

### A. Custom localhost JSON-RPC/WebSocket server

This would let a CLI send custom commands to an app that is already running. It is technically feasible, but it creates a new privileged protocol, authentication and port-discovery rules, lifecycle handling, cross-platform transport concerns and another command schema. It also does not solve DOM interaction by itself. The project would still need a browser automation layer for clicking and inspecting React elements.

**Recommendation:** do not build this first. Reconsider it only if WebDriver cannot support a concrete workflow that MosaicPlus needs.

### B. Backend-only Rust CLI

A Rust CLI could reuse domain APIs or expose selected project operations, but it would not test the actual WebView, React event handlers, dialogs, layout or window behavior. It would overlap with the existing Tauri IPC surface and the current Rust E2E tests.

**Recommendation:** keep Rust domain operations in Rust tests and use the existing Tauri command contract for desktop automation.

### C. Direct `tauri-driver` client

Driving the platform's native WebDriver directly can be useful for custom harnesses, but the official Tauri documentation describes narrower direct-driver desktop support than the embedded WebdriverIO service. It is not the best default if a consistent cross-platform test harness is desired.

**Recommendation:** use the embedded WebdriverIO provider first. Revisit direct `tauri-driver` only for a platform-specific or tooling constraint.

## 12. Repository Integration Map

| File or directory | Expected responsibility in this design |
|---|---|
| `src-tauri/src/main.rs` | Parse `--debug` and select the application runtime mode |
| `src-tauri/src/lib.rs` | Register debug-only plugins and preserve normal shutdown behavior |
| `src-tauri/Cargo.toml` | Add optional automation feature/dependencies; keep them out of defaults |
| `src-tauri/capabilities/` | Keep WebDriver permissions in an automation-only capability/configuration |
| `src-tauri/tauri.conf.json` | Keep normal desktop configuration free of automation-only settings |
| `src-tauri/src/modules/ipc/mod.rs` | Continue to own the real command registry and command names |
| `src/backend/commands.ts` | Remain the frontend's typed backend contract |
| `src/app/Bootstrap.tsx` | Add deterministic test startup behavior without restoring a developer's last project |
| `src/state/uiConfig.ts` | Support isolated test persistence without changing normal user behavior |
| `src/` interactive components | Add stable automation IDs to important controls |
| `tools/mosaicplus-debug/` | Implement the CLI, interactive session, scripts and CLI tests |
| `tests/e2e/` or `tools/mosaicplus-debug/tests/` | Store desktop automation scenarios and regression suites |

## 13. Official References

- [Tauri v2 — WebDriver testing](https://tauri.app/develop/tests/webdriver/) — recommended WebdriverIO integration, platform options and embedded provider.
- [Tauri v2 — Tests](https://v2.tauri.app/develop/tests/) — distinction between Rust unit/integration tests and WebDriver end-to-end tests.
- [WebdriverIO — Tauri configuration](https://webdriver.io/docs/desktop-testing/tauri/configuration) — `appBinaryPath`, `appArgs`, provider and logging configuration.
- [WebdriverIO — Tauri plugin setup](https://webdriver.io/docs/desktop-testing/tauri/plugin-setup) — Tauri plugin responsibilities and required permissions.
- [WebdriverIO — Tauri API reference](https://webdriver.io/docs/desktop-testing/tauri/api) — `browser.tauri.execute()` and command mocking.
- [WebdriverIO — Tauri usage examples](https://webdriver.io/docs/desktop-testing/tauri/usage-examples) — DOM interaction and direct Tauri API examples.

---

## Final Decision

Implement a debug-only WebdriverIO control path and expose it through a small TypeScript CLI. Make `--debug` an explicit runtime switch passed to the Tauri process, but require an opt-in automation build and debug-only capabilities before that switch can activate privileged features.

Use the real UI for UI tests and the existing Tauri commands for backend setup and inspection. Preserve the current Rust tests as the authoritative fast test layer for domain behavior. This gives MosaicPlus a practical way to run automated desktop tests without creating a second application architecture or a custom remote-control protocol.
