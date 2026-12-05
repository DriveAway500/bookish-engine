# MosaicPlus: Technical Report for Implementing a JavaScript and CSS Mod System

**Type:** Research, architecture, and implementation plan report  
**Creation date:** December 5, 2026  
**Document version:** 1.0  
**Project:** MosaicPlus  
**Prepared and signed by:** ChatGPT (GPT-6)  
**Nature:** Independent technical analysis based on the supplied material and consulted public documentation

---

## Executive Summary

MosaicPlus can provide a mod system capable of significantly changing its interface and behavior without requiring continuous modifications to the core. This, however, depends on an initial architectural change: creating a **Mod Host** with a versioned public API, defined contribution points, and adapters between that API and the application's internal services.

The central recommendation is to develop extensibility in stages, without starting with an unrestricted plugin system:

1. **Visual contract:** CSS tokens, `data-mosaic-*` attributes, themes, and snippets.
2. **Declarative contributions:** commands, shortcuts, domains, menus, settings, and renderers.
3. **Trusted JavaScript mods:** execution in the main webview, with explicit consent and the same privilege level as the application's frontend.
4. **Versioned semantic API:** custom types, documented events, asynchronous services, and an adapter layer that hides internal details of React, Zustand, Rust, and DTOs.
5. **Selected hooks and slots:** interception and UI composition points only where there are concrete use cases.
6. **Untrusted sandboxed widgets:** isolated iframe and validated RPC communication, with no direct access to Tauri IPC.

The most important security decision is unambiguous: **a JavaScript mod running in the same context as the main frontend cannot be isolated through individual manifest permissions**. Tauri 2 controls permissions by origin, window, and webview, not by JavaScript file or ES module. Therefore, `permissions` in `mod.json` can guide consent and restrict use of the host-mediated API, but it is not a security barrier against a malicious mod that is already running in the main context.

For MosaicPlus, this means that UI mods capable of freely changing the application must be classified as **trusted mods**. Code coming from a cloned project must not be executed automatically. Installation and activation require an explicit user decision, and the trust state must be stored outside the repository.

The public API must also not mirror the current implementation. Mods must not import stores, internal components, `invoke`, Rust DTOs, or internal action names. They must operate through their own facade, such as `mosaic.v1`, with stable semantic models and internal adapters. This allows the frontend and backend to be refactored without turning every refactor into a breaking change for mods.

> **Verdict:** the proposal is viable and has the potential to greatly extend the useful life of MosaicPlus, but it should be treated as an internal platform with its own contract, tests, and compatibility policy. The first release should be deliberately small and experimental.

---

## 0. Scope, Sources, and Limits of This Analysis

This report organizes and expands two sets of information supplied in the conversation:

- the initial proposal for a JavaScript/CSS mod system, including loading, Tauri capabilities, CSS, contributions, hooks, slots, sandboxing, storage, and roadmap;
- the document about the stability of a public mod API in the face of frontend and backend changes.

The following current references were also consulted on **December 5, 2026**: Tauri 2, the Tauri Rust API, CodeMirror 6, MDN, and Visual Studio Code extension documentation.

### 0.1 What Was Verified and What Was Not

**Verified in external documentation:** documented behavior of Tauri 2 capabilities and permissions; asset protocol scope; handling of hidden directories in globs; CSP; custom URI schemes; dynamic ACL; Isolation Pattern; `Compartment` in CodeMirror; CSS cascade layer rules; and the contribution and extension models of VS Code.

**Provided as project information:** existence of `src/backend/`, Rust/TypeScript contract tests, Zustand stores, CodeMirror 6, eight backend events, approximately 36 Tauri commands, `book.json`, canvases, the `.mosaicplus/` directory, `paths::layout`, `is_loadable_path`, product invariants P1–P8, and details about DTOs and stores.

**Not performed:** no audit of the MosaicPlus source code was carried out for this task. The repository, `Cargo.lock`, `tauri.conf.json`, actual capabilities, command implementations, stores, React components, and current layout were not directly inspected. Therefore, details specific to the state of MosaicPlus are treated as supplied information, not as conclusions from an independent code review.

The current Tauri documentation consulted on docs.rs identifies version **2.13.0**. This does not mean MosaicPlus uses that version. Before implementation, the actual version must be confirmed in `src-tauri/Cargo.lock`, and the features must be tested against it.

### 0.2 Reading Convention

- **Finding:** information supported by the documentation or supplied material.
- **Recommendation:** an architectural decision proposed for MosaicPlus.
- **Audit item:** a detail that must be checked in the actual code before becoming an implementation task.

---

## 1. System Goals and Boundaries

### 1.1 Goals

The system should allow third parties or the user themselves to:

- change the application's appearance through themes and CSS snippets;
- add commands and shortcuts;
- register UI domains or tabs, such as a timeline, character board, or goals panel;
- add context-menu items;
- extend the Markdown editor experience;
- provide renderers for canvas pieces and visualization extensions;
- provide Markdown renderers and, in the future, exporters;
- observe public application events;
- persist their own settings and data;
- compose the interface through documented slots.

These contributions must work without a mod depending on MosaicPlus internal files. The internal implementation may change as long as the public contract remains semantically compatible.

### 1.2 What Must Not Be Promised

It is not realistic to promise that mods will survive every application change. A public API creates dependencies: any observable behavior may eventually be used by a mod. Hyrum's Law describes precisely this risk.

The achievable guarantee is narrower:

> Compatible mods continue to work while MosaicPlus preserves the documented semantics of the API's major version. Incompatible changes are announced, go through deprecation, and are introduced in a later major version.

It must also not be promised that a high-integration JavaScript mod is safe just because it declares `files:read` or `canvas:write`. This list does not create execution isolation in the main webview.

### 1.3 Non-Goals for the First Version

The first version should not attempt to provide:

- automatic execution of code from cloned projects;
- a remote marketplace or automatic updates of external scripts;
- per-script permissions inside the main webview;
- unrestricted access to the filesystem;
- direct access to arbitrary Rust commands;
- unrestricted replacement of any React component;
- a stable API for Zustand stores or internal CodeMirror classes;
- execution of native code or helper processes;
- a guarantee of strong isolation for JavaScript UI plugins.

These capabilities would increase the attack surface, the number of contracts that must be maintained, and debugging complexity before a real mod community exists.

---

## 2. Recommended Architecture

The architecture must separate three things that often end up mixed together: **the mod package**, **the public API**, and **the application's internal implementation**.

```text
┌──────────────────────────────────────────────────────────────┐
│                         Mod Packages                          │
│       mod.json · main.js · styles.css · assets/               │
└──────────────────────────────┬───────────────────────────────┘
                               │ validation, trust, and loader
┌──────────────────────────────▼───────────────────────────────┐
│                          Mod Host                             │
│  discovery · lifecycle · activation · dispose · logs          │
│  compatibility · settings · storage · subscriptions            │
└──────────────────────────────┬───────────────────────────────┘
                               │
┌──────────────────────────────▼───────────────────────────────┐
│                    @mosaicplus/mod-sdk                        │
│                 public types, helpers, contracts              │
└──────────────────────────────┬───────────────────────────────┘
                               │
┌──────────────────────────────▼───────────────────────────────┐
│                       Host API mosaic.v1                      │
│  app · projects · commands · ui · canvas · editor · storage   │
│                 public events, models, and errors             │
└──────────────────────────────┬───────────────────────────────┘
                               │ anti-corruption adapters
┌──────────────────────────────▼───────────────────────────────┐
│                MosaicPlus Internal Services                    │
│          React · Zustand · components · domain logic           │
└──────────────────────────────┬───────────────────────────────┘
                               │
┌──────────────────────────────▼───────────────────────────────┐
│                       src/backend/                             │
│             Rust/TypeScript bridge and existing contracts      │
└──────────────────────────────┬───────────────────────────────┘
                               │ IPC
┌──────────────────────────────▼───────────────────────────────┐
│                    Rust Commands and Services                  │
└──────────────────────────────────────────────────────────────┘
```

### 2.1 Anti-Corruption Layer

The Host API must be the only supported interface for mods. A mod must not import:

- `@/backend` or equivalent internal paths;
- Zustand stores;
- application React components;
- `invoke` functions or Tauri APIs directly;
- DTOs generated from Rust structures;
- private helpers used for serialization or persistence.

The rule is simple: **mods know the public MosaicPlus model, not its implementation**.

If the frontend replaces Zustand, the facade changes internally. If the backend renames a command, the adapter changes. If the persisted canvas format evolves, the mod continues receiving the same public objects as long as the semantics are preserved.

### 2.2 Parallel Versions

The public API must be independent of the application version. One possible structure:

```text
@mosaicplus/mod-sdk
  ├── mosaic.v1
  ├── mosaic.v2        (when it exists)
  └── mosaic.unstable  (experimental)
```

When `v2` is created, `v1` can continue as an adapter over the current internal services. This avoids maintaining two complete implementations of the business logic.

### 2.3 The Host, Not the Mod, Controls the Lifecycle

The mod exports an activation function and returns a cleanup function. The host controls when to activate it, which contributions to accept, when to deactivate it, and how to record errors.

Conceptual example:

```ts
import { defineMod } from "@mosaicplus/mod-sdk";

export default defineMod({
  activate(ctx) {
    const command = ctx.commands.register("focus.toggle", {
      title: "Toggle focus mode",
      run: async () => {
        // Action provided by the mod.
      },
    });

    const event = ctx.events.on("project:opened", async ({ project }) => {
      // React to the public event.
    });

    return () => {
      command.dispose();
      event.dispose();
    };
  },
});
```

The real API should be smaller than this example suggests. Each service should exist because a use case has demonstrated its need.

---

## 3. Trust and Security Model

MosaicPlus should clearly present three classes of content. They do not offer the same level of power and should not share the same security messaging.

| Class | Execution | Can it change the main UI? | Backend access | Recommended use |
|---|---|---:|---:|---|
| Theme/CSS snippet | Main webview, without the mod's JavaScript logic | Yes, visually | Should not receive its own access | Visual customization |
| Trusted JavaScript mod | Main context | Yes, through registries and slots | Through the host API; technically inherits the frontend's authority | Deep extensions |
| Sandboxed widget | Isolated iframe, without an IPC capability | Not directly | Only RPC explicitly offered by the host | Untrusted content or isolated panels |

### 3.1 Trusted Mods in the Main Webview

A mod that executes in the main context has the same JavaScript context as the application. There is no reliable security boundary between ES modules loaded into the same page.

Even if the host exposes only `ctx.api.canvas.read()`, a malicious mod may attempt to access APIs that are already available in the frontend, including the Tauri IPC layer. The manifest's `permissions` list does not prevent this attempt.

Therefore:

- installing a JavaScript mod must be a conscious user decision;
- the activation screen must state that the mod executes code with the privileges of the MosaicPlus frontend;
- local and global mods must be treated with the same caution;
- project mods must never be activated automatically;
- remote code must not be silently downloaded and executed;
- safe mode must be able to start the app without loading any mods.

The permission declared in the manifest is still useful as a **consent contract and filter for the public API**. It allows the host to report which services the mod intends to use, reject registrations that were not authorized, and display a permission summary. It is not a sandbox.

### 3.2 Iframe Widgets

For untrusted code, the most defensible model is an iframe with minimal sandboxing:

```html
<iframe sandbox="allow-scripts"></iframe>
```

Do not add `allow-same-origin` to the iframe when it needs to remain isolated. MDN warns that combining `allow-scripts` and `allow-same-origin` for same-origin content may allow the content to remove its own sandbox restrictions.

Communication should use a small RPC protocol over `postMessage`, with:

- an explicit list of permitted methods;
- validation of `event.source`;
- validation of `origin` according to the iframe configuration;
- an unpredictable session identifier;
- schema validation for every message;
- a payload size limit;
- responses containing a request identifier;
- timeout and cancellation in the host;
- no internal objects or function references transferred to the iframe.

The widget must not receive `window.__TAURI__`, `invoke`, stores, or references to host components. If it needs to persist data, it requests a mod-specific storage namespace from the host through RPC.

**Functional limitation:** the iframe can draw its own panel, but it cannot directly replace navigation, the canvas, or central components in the main webview. This limitation is part of the isolation benefit.

### 3.3 Tauri's Isolation Pattern Is Not the Mods' Sandbox

Tauri's Isolation Pattern intercepts frontend IPC messages before they reach the Core, using an isolation application in an iframe. It was designed to validate or reject IPC calls coming from a potentially compromised frontend.

This does not mean that each JavaScript mod loaded in the main webview receives its own isolated context. If a mod executes in the same frontend context, it still has access to the page and the JavaScript available there. The Isolation Pattern can act as an additional IPC protection layer, but it does not replace the mods' trust model.

Reference: [Tauri — Isolation Pattern](https://v2.tauri.app/concept/inter-process-communication/isolation/).

### 3.4 Sensitive Operations

Actions such as `git push`, `git commit`, file deletion, and version restoration must have guards in the backend, not only in the UI or JavaScript API.

Recommendations:

- do not allow auto-commit by mods;
- require user confirmation for destructive operations;
- validate path scope and operation state in Rust;
- where applicable, use one-time authorization tokens generated by a real interaction with the host UI;
- do not trust a `confirmed: true` boolean sent by the mod;
- record which mod requested the operation and which authorization was granted.

A confirmation displayed by the mod itself has no value as a security barrier: a mod can draw a fake interface. Confirmation must be provided by the host, outside the mod's visual control.

### 3.5 CSS Also Requires Care

CSS is not equivalent to JavaScript code, but it can hide controls, overlay content, spoof visual elements, and load external resources through URLs. A theme should not be presented as a harmless extension or as something incapable of deceiving the user.

The first version can limit CSS to local files in the package, reject remote `@import`, and avoid loading fonts or images from external URLs. CSP should be configured so it does not broadly permit external domains.

---

## 4. What the Current Tauri 2 Documentation Means for the Project

This section corrects and expands the technical statements in the initial proposal.

### 4.1 Capabilities Are Associated with Windows and Webviews, Not Scripts

Tauri defines capabilities to grant or deny permissions to windows and webviews. A window or webview that does not match any capability has no access to the IPC layer. When the same context matches more than one capability, the permissions and boundaries of those capabilities are combined.

This confirms the main point of the original proposal: **two mods in the same main webview cannot receive independent Tauri permission sets**.

The `webviews` configuration can select webview labels, including through glob patterns. For real capability-based isolation, content must be in another webview or another origin context to which permissions can be assigned separately.

References: [Tauri — Capabilities](https://v2.tauri.app/security/capabilities/) and [Tauri — Capability Reference](https://v2.tauri.app/reference/acl/capability/).

#### Note on Custom Commands

The current documentation also states that, by default, commands registered by the application with `tauri::Builder::invoke_handler` are available to the application's windows and webviews, unless more restrictive configuration is applied through `AppManifest::commands` and the ACL.

The supplied material states that MosaicPlus has approximately 36 commands and that the main window's current capability includes `core:default` and `dialog:default`. The actual number of commands and effective configuration must be audited in the repository. It should not be inferred that `core:default` alone is the source of exposure for all custom commands.

### 4.2 Dynamic ACL Exists, but Does Not Solve Per-Mod Privileges

Tauri's Rust API provides `Manager::add_capability` through the `dynamic-acl` feature. A capability can be added at runtime. The current crate documentation identifies this feature and the `CapabilityBuilder` API.

This is useful for creating dynamic permissions for a separate execution context. It does not, however, change the fundamental scope of authorization: the capability remains associated with an origin, window, and webview. It does not identify which JavaScript module made the call.

Practical consequence: the architecture must not assume that the host can add a different capability for each mod running in `main`. That would require genuinely separate execution contexts and a guarantee that a mod's code cannot execute in the privileged context.

References: [Tauri — Runtime Authority](https://v2.tauri.app/security/runtime-authority/), [docs.rs — RuntimeCapability](https://docs.rs/tauri/latest/tauri/ipc/trait.RuntimeCapability.html), and [docs.rs — CapabilityBuilder](https://docs.rs/tauri/latest/src/tauri/ipc/capability_builder.rs.html).

### 4.3 Asset Protocol and `.mosaicplus/`

The asset protocol allows files on disk to be served to the WebView. It must be enabled and have a `scope` that authorizes the required paths. A path outside the configured scope will not be loaded.

There is an important Unix-specific detail: `requireLiteralLeadingDot` is `true` by default. With this behavior, globs such as `*`, `?`, and `**` do not cross path components that begin with a dot, such as `.mosaicplus` or `.cache`.

This confirms the edge case identified in the initial material. To expose mods inside `.mosaicplus/mods/`, use a scope that names this directory literally or explicitly configure the option. The recommendation is **not to disable this protection globally** just to make mod loading easier. Prefer a narrow, literal scope.

The documentation also recommends `**/*` instead of a generic `**` for patterns intended to cover files in a tree, and warns against broad scopes such as `**/*` or the entire `$HOME` directory.

Reference: [Tauri — Asset Protocol Scope](https://v2.tauri.app/security/asset-protocol/).

### 4.4 Custom URI Scheme for Serving Modules

Tauri allows a custom URI protocol to be registered through `register_uri_scheme_protocol` or `register_asynchronous_uri_scheme_protocol`. The protocol can serve files to the webview and is an alternative to the asset protocol or reading files through a Rust command.

There are two operational observations:

1. A protocol registered in the `Builder` is available to all webviews. The plugin API documentation also notes that the protocol must be registered when the webview is created.
2. The URL origin differs by platform: macOS, iOS, and Linux normally use `mosaic-mod://localhost/...`; Windows and Android use `http://mosaic-mod.localhost/...` by default. This affects CSP, CORS, and testing.

Therefore, a custom protocol is viable, but it requires platform-specific origin handling and testing in the real WebView on every supported system.

**Recommendation:** use a custom protocol only when the JavaScript loader enters scope. The Rust handler must not accept arbitrary absolute filesystem paths supplied by the URL. It should resolve `modId` and a relative path within a trusted registry of installed packages, canonicalize the target, and reject any attempt to leave that mod's directory.

Reference: [docs.rs — tauri::Builder, URI Scheme Protocols](https://docs.rs/tauri/latest/tauri/struct.Builder.html).

### 4.5 CSP, Blob URLs, and Dynamic Imports

Tauri documentation states that CSP protection is enabled when the application defines a policy in `tauri.conf.json`. During the build, Tauri injects hashes and nonces to allow scripts and styles generated by the application itself. The documentation recommends avoiding remote scripts and keeping the policy restrictive.

If `csp` is `null`, the application is not using a project-defined CSP through that configuration. This makes it easier to prototype a loader with Blob URLs, but **it is not a reason to keep the policy disabled in production**.

Important points:

- `blob:` in `img-src` does not automatically authorize Blob scripts; CSP directives are independent;
- if `import()` loads Blob modules under an active CSP, the Blob origin must be allowed by the applicable directive, normally `script-src`;
- a module imported from a Blob does not have the same relative-path resolution as a file served from a hierarchical URL;
- imported modules can have their own dependencies, so bundling a mod into one bundle or serving its tree through a dedicated protocol simplifies resolution;
- `unsafe-eval` must not be added as a generic solution for loading plugins.

The Blob-based loader is technically interesting for an isolated-module prototype, but it must not be chosen without testing CSP, transitive imports, source maps, errors, and WebView behavior on Linux, Windows, and macOS.

**Recommendation:** for a mod platform with ESM modules and local dependencies, prioritize an asset protocol controlled by the host, with a dedicated URL namespace, explicit CSP, and file resolution restricted to the package. The Blob approach can remain an experimental prototyping option.

Reference: [Tauri — Content Security Policy](https://v2.tauri.app/security/csp/).

### 4.6 `file://` Must Not Be the Module Distribution Mechanism

The architecture should not depend on loading `file://` files directly from the main Tauri page. This path introduces origin differences, WebView policies, and cross-platform behavior. The supported and controllable solution is to serve assets through an application protocol, with explicit scope and policy.

The protocol should be the single access point for scripts, styles, and package assets. This prevents the loader from depending on generic filesystem read permissions.

### 4.7 Tauri Isolation Pattern

The Isolation Pattern protects IPC communication; it is not a per-process extension system. It can complement application security, especially if untrusted content exists in the frontend, but it does not replace an individual sandboxed iframe for widgets.

Reference: [Tauri — Isolation Pattern](https://v2.tauri.app/concept/inter-process-communication/isolation/).

---

## 5. Mod Loading Strategy

### 5.1 Methods Considered

| Method | Advantages | Limitations | Decision |
|---|---|---|---|
| Asset protocol | Tauri solution for serving files; configurable scope | Requires scope; hidden directories need attention; test ESM imports and CSP | Valid option |
| Rust reads the file and creates a Blob URL | Direct loader; does not need to expose the entire directory through the asset protocol | CSP `script-src`; relative imports; module cache; bundling required | Good prototype, not the first production choice |
| Custom URI scheme | Dedicated namespace, controlled Rust resolution, serves JS/CSS/assets | Requires handler, per-platform CORS/CSP, path and MIME validation | **Recommended for the production loader** |
| Direct `file://` | Appears simple | Origin and behavior vary between WebViews; does not provide an adequate security contract | Do not use |

### 5.2 `mosaic-mod://` Protocol Contract

The public URL should not contain a filesystem path. It should contain only a package identifier and a relative path:

```text
mosaic-mod://<mod-id>/dist/main.js
mosaic-mod://<mod-id>/styles.css
mosaic-mod://<mod-id>/assets/icon.svg
```

The Rust handler must:

1. validate the mod identifier;
2. verify that the package is installed and authorized for loading;
3. normalize the relative path;
4. reject `..`, absolute paths, drive prefixes, and invalid separators;
5. canonicalize the final path;
6. confirm that the path remains inside the package root;
7. reject symlinks that escape the root;
8. accept only regular files;
9. set the correct MIME type;
10. return explicit error responses;
11. log failures without printing sensitive package contents.

Validation must happen in Rust, not only in TypeScript. A path that appears safe can become unsafe after resolving symlinks.

### 5.3 ESM, CSS, and Dependencies

Mods should distribute JavaScript already bundled for the MosaicPlus runtime. The host should not run npm, Node.js, Vite, or a bundler while the application starts.

For the first version:
- ESM entry point;
- mod bundle with private dependencies included;
- React and host-shared libraries marked as `external` only when the contract explicitly allows it;
- CSS as a separate file;
- assets referenced through URLs on the mod protocol;
- no CDN imports;
- no runtime resolution of npm packages.

The mod build must produce an artifact that the host can validate and load without a development environment.

### 5.4 Loader Rules

The loader must maintain an explicit state for each mod:

```text
DISCOVERED
    ↓
VALIDATED
    ↓
AWAITING_TRUST ── denial ──> DISABLED
    ↓ approval
ENABLED
    ↓ activation
ACTIVATING
    ├── success ──> ACTIVE
    └── failure ───> FAILED
                      ↓
                 DISABLED / SAFE MODE
```

The host must distinguish between manifest failure, API incompatibility, import failure, activation exception, contribution error, and visual component failure.

The loader must also:

- validate the manifest before executing any script;
- apply limits to file sizes and file counts;
- prevent duplicate loading of the same `id` and version;
- prevent circular dependencies between mods in the first version;
- load CSS only after the trust decision;
- respect declared activation events;
- collect registrations and subscriptions for disposal;
- record activation duration and errors;
- prevent a mod from blocking the critical path for opening a project.

**Note:** ES modules loaded through `import()` are cached in the runtime's module map. Complete unloading of code must not be promised just by removing the `<style>` element and calling `dispose`. For predictable deactivation, remove contributions and side effects, but assume that the module instance may remain in memory until the webview is closed. Restarting the application may be necessary for complete cleanup.

---

## 6. Data and Directory Organization

Separating code, project data, local preferences, and trust is fundamental. Putting everything inside `.mosaicplus/mods/` makes it easier to version mods with the project, but creates the risk of executing code when opening a third-party repository.

### 6.1 Recommended Structure

```text
MosaicPlus App Data/
├── mods/
│   └── <mod-id>/
│       ├── mod.json
│       ├── dist/
│       │   └── main.js
│       ├── styles.css
│       └── assets/
├── mod-state/
│   └── <mod-id>/
│       └── state.json
├── mod-settings/
│   └── <mod-id>.json
├── workspace-trust.json
└── cache/
    └── mods/

Project/
└── .mosaicplus/
    ├── book.json
    ├── canvases/
    ├── mods/
    │   └── <mod-id>/
    │       ├── mod.json
    │       ├── dist/main.js
    │       └── styles.css
    ├── mod-data/
    │   └── <mod-id>/
    │       └── project-state.json
    └── mod-settings/
        └── <mod-id>.json
```

This structure is a proposal, not a claim about the full current layout of MosaicPlus.

### 6.2 Global Data

App Data should contain:

- mods installed for the user;
- global mod settings;
- local state that does not need to be shared;
- workspace trust decisions;
- package and metadata cache.

The directory should be resolved through the Tauri path API (`app_data_dir` or the equivalent available in the version being used), not through OS-specific hardcoded paths.

### 6.3 Project-Level Data

Only data that makes sense to travel with the project should be stored inside `.mosaicplus/`:

- mods that the project declares or includes;
- settings that need to be shared between collaborators;
- data produced by a mod that is relevant to the project.

The project must never be able to store a trust decision that authorizes itself. Trust is a local preference, outside the repository.

### 6.4 Workspace Trust

When opening a project containing `.mosaicplus/mods/`, MosaicPlus should indicate that executable code is associated with the project and ask whether the user wants to trust and activate the mods.

The trust decision must be stored in App Data, not in the project itself. A more secure way to identify approved content is to combine:

- the canonical workspace path;
- the mod identifier;
- the version;
- the hash of the package or set of executable files.

If the content changes, the host must invalidate the previous approval or request confirmation again. Trusting only the name or `id` allows the code to be replaced while retaining the same declared identity.

### 6.5 Mod Storage Policy

The mod must not receive arbitrary filesystem access. It receives a namespace:

```ts
ctx.storage.get("lastRun");
ctx.storage.set("lastRun", Date.now());
ctx.storage.delete("lastRun");
```

The implementation resolves the namespace from `modId` and a scope defined by the host. Recommended separation:

| Scope | Location | Versioned in Git? | Examples |
|---|---|---:|---|
| `global` | App Data | No | User preference, last opened panel |
| `workspace` | `.mosaicplus/mod-data/<id>/` | Optional, according to project policy | Character metadata, shared panel state |
| `cache` | App Data/cache | No | Regenerable indexes, previews |

The SDK must enforce size limits, validate serializable data, and define the behavior of `flush`. Do not expose physical paths in the public contract.

### 6.6 Integration with the Current Layout

The supplied material states that `paths::layout` and `is_loadable_path` currently handle `book.json` and canvases and protect `.mosaicplus/` from generic file commands.

This protection must be preserved. The mod system needs a dedicated Rust service to read manifests, list authorized files, and persist mod data. The entire `.mosaicplus/` folder must not be opened to generic filesystem commands just to make the loader work.

---

## 7. Package Format and Manifest

### 7.1 Package Structure

```text
mods/<mod-id>/
├── mod.json
├── dist/
│   └── main.js
├── styles.css
├── assets/
└── README.md
```

`main.js` and `styles.css` are individually optional. A theme mod may contain only CSS; a command mod may contain only JavaScript.

### 7.2 Proposed Manifest

```json
{
  "manifestVersion": 1,
  "id": "com.example.focus-writer",
  "name": "Focus Writer",
  "version": "1.0.0",
  "apiVersion": "^1.0.0",
  "entry": "dist/main.js",
  "styles": ["styles.css"],
  "activationEvents": [
    "onAppReady",
    "onProjectOpen",
    "onCommand:focus.toggle"
  ],
  "permissions": [
    "commands.register",
    "ui.domains.register",
    "canvas.read"
  ],
  "settings": {
    "type": "object",
    "properties": {
      "typewriter": {
        "type": "boolean",
        "default": true
      }
    }
  }
}
```

### 7.3 Fields and Semantics

| Field | Required | Purpose |
|---|---:|---|
| `manifestVersion` | Yes | Manifest format version; independent of the host API version |
| `id` | Yes | Stable global identifier; use a namespaced format |
| `name` | Yes | Name displayed to the user |
| `version` | Yes | Mod package version, using SemVer |
| `apiVersion` | Yes | Range of MosaicPlus API versions the mod declares support for |
| `entry` | No | ESM entry point, relative to the package root |
| `styles` | No | List of local CSS files in the package |
| `activationEvents` | No | Events that authorize lazy activation |
| `permissions` | No | Permissions requested for the host-mediated API and for consent |
| `settings` | No | Preference schema, not persisted values |

The trust class must not be defined by the mod itself through a field such as `trusted: true`. Trust is a decision made by the user and the host, not a package declaration.

### 7.4 Validation

The project already uses Zod, according to the supplied information. The manifest can be validated with a Zod schema in the frontend, but essential validation must also exist in Rust or be performed by a parser/validator whose input is controlled by the host.

Validate at least:

- type and maximum size of every field;
- `id` format;
- SemVer for `version` and `apiVersion`;
- relative paths without traversal;
- extension and type of declared files;
- uniqueness of commands and contributions;
- unknown fields according to the compatibility policy;
- allowed values for `activationEvents` and `permissions`.

The manifest is untrusted data. Do not execute code, load CSS, or register contributions before validating the package and deciding its trust status.

---

## 8. Public API: Types, Semantics, and Stability

### 8.1 Custom Public Types

Do not expose Rust structures or internal store states. Define domain types in camelCase, for example:

```ts
export interface Piece {
  id: string;
  title: string;
  content: string;
  folderId: string | null;
  metadata: Record<string, unknown>;
}

export interface Connection {
  id: string;
  sourcePieceId: string;
  targetPieceId: string;
  label?: string;
}

export type FolderRef =
  | { kind: "root" }
  | { kind: "folder"; id: string };

export interface ReadingOrder {
  items: Array<{ pieceId: string; position: number }>;
}
```

The examples are illustrative. The actual types must reflect existing domain concepts and be defined after reviewing the current models.

The `FolderRef` example resolves a relevant issue from the supplied material: `selectedFolder === null` means “nothing selected,” while `selectedFolder === ""` means “root.” This distinction must not leak into mods. The API should represent the cases semantically, without using an empty string as a sentinel.

### 8.2 Do Not Leak Rust DTOs

The supplied material points out that current DTOs still expose details such as `snake_case`, `edge_resolutions`, and `Resolution`. This is appropriate for an internal serialization boundary, but not for a plugin API.

The adapter should convert:

```text
Rust DTO / IPC contract
        ↓
internal TypeScript adapter
        ↓
public mosaic.v1 model
        ↓
mod
```

Renaming an internal field must not cause a public API change.

### 8.3 Asynchronous Operations

Operations that query or modify data should be asynchronous (`Promise`). This allows an operation to move from the frontend to the backend without changing its public call shape.

Local registrations, such as `commands.register()` or `events.on()`, may be synchronous if they immediately return a `Disposable` object. The important rule is not to expose a synchronous operation that depends on the latency or execution location of the implementation.

### 8.4 Errors

Define a public error format:

```ts
export interface MosaicError {
  code: string;
  message: string;
  details?: Record<string, unknown>;
}
```

Codes must be stable. The set must remain open: mods need to handle unknown codes without failing because they assume the union can never grow.

Do not directly forward Rust exceptions, internal stack traces, or third-party library messages. Convert errors into documented semantic categories, keeping technical details in the host logs.

### 8.5 Events

Events must have stable names and additive payloads. The documentation must state:

- exactly when the event is emitted;
- whether it fires before or after persistence;
- whether the payload represents a snapshot or an incremental change;
- whether events can be grouped or repeated;
- whether ordering between two events is guaranteed;
- how a consumer should recover state after missing a notification.

Do not promise an ordering between `file:saved` and `project:uncommitted-changed` if the host cannot guarantee it.

If ordering is essential, define a composite event or a monotonic sequence. Otherwise, document the order as not guaranteed.

### 8.6 Functional Capabilities

In addition to `apiVersion`, expose capability detection:

```ts
if (ctx.has("canvas.readingOrder")) {
  const order = await ctx.book.getReadingOrder();
}
```

The version answers “which major contract is available?” The capability answers “is this specific feature available in this build, platform, or configuration?”

### 8.7 Versioning and Stability

Use four levels:

| Level | Meaning |
|---|---|
| `stable` | Guaranteed within the API's major version |
| `beta` | Usable contract, but subject to adjustments in minor versions with notice |
| `experimental` | No compatibility guarantee; `mosaic.unstable` namespace |
| `internal` | Not accessible to mods |

Use TSDoc tags such as `@since`, `@deprecated`, and `@stability`.

Suggested policy:

- a `stable` API cannot be removed or change semantics within the same major version;
- a `beta` API may evolve in minor versions, always with a changelog;
- an experimental API may change without a formal deprecation period;
- a deprecated API must emit a warning per mod;
- keep deprecated APIs for at least two minor releases or six months, whichever is longer;
- breaking removals only in a new major version;
- maintain an adapter for the previous version while relevant mods remain in use.

This period is a policy recommendation, not a technical requirement.

---

## 9. Contributions, Hooks, and Slots

### 9.1 Declarative Contributions First

Declarative contributions are easier to validate, document, and maintain than APIs that allow modification of any part of the application.

Recommended initial registries:

- commands;
- shortcuts;
- domains/tabs;
- menu items;
- settings;
- notifications;
- Markdown renderers with a limited contract.

The manifest may declare static metadata so the host can discover contributions without executing the mod. Execution logic remains in `main.js`.

VS Code's Contribution Points documentation is a useful reference: the manifest declares contributions that the host understands and integrates without relying on arbitrary UI manipulation. [VS Code — Contribution Points](https://code.visualstudio.com/api/references/contribution-points).

### 9.2 Domain Registry

The supplied material states that Structure, Versions, and Book are currently hardcoded. Navigation should be migrated to an internal registry with a defined interface.

A registered domain must declare at least:

- stable `id`;
- title;
- icon through an identifier supported by the host;
- availability condition;
- component or renderer;
- activation policy;
- display order or group;
- behavior when the mod becomes unavailable.

Do not allow a mod to inject arbitrary HTML into the navigation tree without a contract. The host must render the item and control its location.

### 9.3 Commands and Shortcuts

The command registry should be the main interaction mechanism between mods and the MosaicPlus UI.

Each command should contain:

- namespaced identifier;
- readable title;
- optional description;
- availability condition;
- callback;
- activation policy;
- metadata for the command palette.

The host must prevent ID collisions and clean up commands when `dispose` runs.

### 9.4 CodeMirror 6

CodeMirror 6 provides `Compartment`, which allows extensions to be reorganized or reconfigured without recreating the entire editor state. This is suitable for features such as vim mode, focus mode, typewriter scrolling, and optional extensions.

However, exposing all `@codemirror/*` types and packages directly creates a version dependency. An upgrade of CodeMirror can become a breaking change for mods.

Recommendation in two stages:

1. provide common features through a custom, more stable editor API;
2. make direct CodeMirror extension registration available in an `experimental` or `beta` namespace, documenting the compatible CodeMirror version.

The host should control the `Compartment` and return a subscription so the extension can be removed when the mod is deactivated.

Reference: [CodeMirror 6 — Reference Manual](https://codemirror.net/docs/ref/).

### 9.5 Hooks

`before` and `after` hooks are powerful, but create additional semantic obligations: ordering between mods, cancellation, argument mutation, error handling, and persistence guarantees.

I do not recommend creating a generic system that allows interception of any store action. I recommend starting with public events and commands registered by the host.

If a use case requires interception, use stable semantic names:

```ts
ctx.hooks.before("canvas.connection.add", handler);
```

Avoid internal names such as `structure.addConnection`.

Before promoting a hook to `stable`, define:

- whether the handler can cancel;
- whether it can transform the payload;
- whether it receives an immutable copy or a mutable object;
- handler execution order;
- behavior when a handler fails;
- timeout or execution limit;
- whether the hook runs before validation, before persistence, or after it.

**Recommendation:** interception hooks should not be part of the first stable API. Start with events and contributions. Add hooks only to operations for which a demonstrated need exists.

### 9.6 Slots

Slots are a controlled way to extend central components. They should be few, named, and documented, for example:

```text
canvas.piece.header
canvas.piece.footer
canvas.connection.overlay
editor.toolbar.trailing
book.sidebar.section
```

Each slot must have its own stable props. Prefer adding or wrapping content. Full component replacement should be rare, experimental, and always have a fallback to the default component.

A failure in a mod component must not crash the entire canvas. Use error boundaries around each visual contribution.

---

## 10. React and Shared Dependencies

The initial material suggests providing React from the host to avoid a second copy and problems with hooks/context. The goal is correct, but making `window.__mosaic.modules.react` a stable public API would be a strong commitment to the frontend implementation.

### 10.1 The Problem with Sharing React

React components and hooks depend on a compatible instance of the runtime. If a mod bundles its own copy of React, there may be incompatibility between the host renderer and the instance used by the component. If the host provides React globally, the API becomes directly dependent on React's version and distribution method.

### 10.2 Recommendation

Do not expose React or Zustand as part of the stable `mosaic.v1` API.

For mod components, deliberately choose one of these strategies:

1. **Declarative API:** the mod registers contributions through data and the host renders native components. This is the most stable alternative.
2. **Experimental shared visual runtime:** the SDK provides the supported React runtime and the mod bundler marks React as `external`. The React major version becomes part of the compatibility matrix.
3. **Sandboxed iframe:** complex untrusted widgets render in their own context and exchange data through RPC.

The second option supports mods capable of building rich parts of the main UI, but it must be declared as a contractual dependency. React must not be treated as a private implementation detail if the SDK allows authors to write React components directly.

### 10.3 SDK

`@mosaicplus/mod-sdk` should contain types, helpers, and contracts, not a copy of the host implementation. The package should be versioned independently and publish TypeScript declarations generated from the public API.

A mod build should use `react`, `zustand`, and `@codemirror/*` as `external` only when the mod mode and SDK version require them. Do not make these libraries mandatory dependencies for every mod.

---

## 11. Candidate Initial Public API Surface

The table below is a **proposed inventory**, not a description of APIs that already exist. Names may change after the actual frontend and backend inventory.

| Area | Candidate operation | Initial level | Notes |
|---|---|---|---|
| App | `app.getInfo()` | Stable | App version and API version |
| App | `app.getCapabilities()` | Stable | Available functional features |
| Project | `projects.getActive()` | Stable | Active project snapshot |
| Project | `projects.onDidOpen()` | Stable | Event after opening is complete |
| Project | `projects.onDidClose()` | Stable | Closing event |
| Commands | `commands.register()` | Stable | Register a namespaced command |
| Commands | `commands.execute()` | Stable | Execute a registered public command |
| Shortcuts | `keybindings.register()` | Beta | Shortcut and conflict policy |
| UI | `ui.domains.register()` | Beta | Register a new domain/tab |
| UI | `ui.menus.register()` | Beta | Contribute menu items |
| UI | `ui.slots.add()` | Experimental | Compose defined visual extension points |
| UI | `ui.notifications.show()` | Stable | Host-controlled notification |
| Settings | `settings.register()` | Stable | Schema and defaults |
| Settings | `settings.get()` | Stable | Validated preference |
| Settings | `settings.set()` | Stable | Persistence through the host |
| Settings | `settings.onDidChange()` | Stable | Settings change notification |
| Storage | `storage.get()` | Stable | Namespace per mod and scope |
| Storage | `storage.set()` | Stable | Validation and data limit |
| Storage | `storage.delete()` | Stable | Delete own key |
| Events | `events.on()` | Stable | Subscribe to a public event |
| Canvas | `canvas.getSnapshot()` | Stable | Snapshot without internal DTOs |
| Canvas | `canvas.getPieces()` | Stable | Read pieces |
| Canvas | `canvas.getConnections()` | Stable | Read connections |
| Canvas | `canvas.createPiece()` | Beta | Mutation validated by host/backend |
| Canvas | `canvas.updatePiece()` | Beta | Update without exposing the store |
| Canvas | `canvas.deletePiece()` | Beta | Destructive operation with guard |
| Canvas | `canvas.addConnection()` | Beta | Domain mutation |
| Book | `book.getReadingOrder()` | Beta | Public model for the linear order |
| Book | `book.setReadingOrder()` | Beta | Validate rules and conflicts |
| Markdown | `markdown.registerRenderer()` | Experimental | Limited rendering contract |
| Editor | `editor.addExtension()` | Experimental | Coupling to CodeMirror 6 |
| Export | `exports.register()` | Experimental | Requires an approved save flow and destination |

A public API with dozens of operations is enough to get started. Do not turn the internal catalog of Rust commands into a public plugin catalog.

### 11.1 Operations That Should Stay Out of the Initial API

- `invoke(commandName, arbitraryArgs)`;
- access to any store;
- arbitrary path read/write;
- arbitrary shell command execution;
- automatic commit or push;
- file deletion without host confirmation;
- direct writing of `book.json` and canvases;
- importing IPC DTOs;
- replacing internal components without a contract.

### 11.2 About the Export API

The initial material notes that JS/CSS mods can only compose operations already exposed by the application and that exporting to a new format requires a way to write a user-selected file.

This is a real limitation of the currently described scope. A Markdown renderer is not automatically a complete exporter. For a stable export API, the host must provide a service that:

1. receives the generated content;
2. validates its type and size;
3. presents a destination dialog or uses an explicit user grant;
4. writes the file with documented semantics;
5. returns a structured result and error.

Do not offer arbitrary file writing as a shortcut to unblock exporters.

---

## 12. Integration with the Current State of MosaicPlus

This table organizes the project information from the supplied material and identifies the work required before opening the API.

| Reported current area | Described situation | Implication for mods | Required work |
|---|---|---|---|
| `src/backend/` | Central Rust/TypeScript bridge | Good location for internal adapters | Preserve it as a core boundary; do not expose it directly |
| `contract.rs` | Existing contract test | Foundation for detecting IPC divergence | Keep it and complement it with a public API contract |
| Rust DTOs | Some fields reflect internal conventions (`snake_case`, `edge_resolutions`, `Resolution`) | Implementation leakage | Create independent public TypeScript models |
| Zustand stores | Some states have unusual internal semantics | Exposure creates permanent dependencies | Never export raw stores |
| `selectedFolder` | `null` and `""` represent different states | Ambiguous sentinel in the public API | Introduce an explicit `FolderRef` type |
| Canvases | `schemaVersion` exists, but an old migration was removed and only v1 is read, according to the supplied information | Mods that write data would become tied to the format | Restore migration/versioning before allowing canvas mutation |
| Backend events | Approximately eight events already exist | Potential source for `ctx.events` | Define names, payloads, timing, and guarantees before exposing them |
| Tauri commands | Approximately 36 commands were mentioned | They should not be exposed individually to mods | Create domain services in the Host API |
| `.mosaicplus/` | Folder is protected by specific file rules | Loader cannot use the generic flow without review | Create a dedicated Rust service for mods and mod data |
| `paths::layout` | Defines the known layout | Requires new formal paths | Add separate locations for mods and their data |
| `is_loadable_path` | Filters what can be loaded | Mods must not become canvases or book files | Preserve the distinction between book content and executable packages |
| Product invariants P1–P8 | Already described as product invariants | Can become semantic API guarantees | Map each public operation to the affected invariants |
| CodeMirror 6 | Editor already uses CM6 | Foundation for extensions | Manage extensions with Compartment; expose the API gradually |
| Zustand | Current stores may use `subscribe` | Internal source for events | Create a public event bus; do not promise the store format |
| CSP | `csp: null` was reported | Blob execution may appear simple | Define explicit CSP before releasing mods |

### 12.1 Product Invariants

Product invariants P1–P8 should be converted into an API guarantee matrix. Every public operation must indicate:

- which invariants it can affect;
- which validations are performed;
- whether a mod failure can leave partially changed state;
- what the transaction boundary of the operation is;
- how state is recovered after an error.

The literal contents of P1–P8 were not included in the material for this task. Therefore, this report does not attempt to reconstruct them or assign meanings to them.

### 12.2 Data Migration

The ability for mods to read and write canvas data increases the cost of compatibility. Before promoting `canvas` to `stable`, MosaicPlus needs a policy for:

- reading older versions;
- migrating to the current version;
- writing only the current format;
- rollback on failure;
- rejecting unknown or invalid data;
- preserving mod data that the application does not understand.

The mod must not be required to know the `schemaVersion` of the physical file. The host should perform the conversion and provide the public model.

---

## 13. API Testing and Governance

Stability does not come from documentation alone. It must be verified automatically.

### 13.1 API Report in CI

Generate a public API report for the TypeScript package with a tool such as API Extractor. Every change must produce a reviewed diff.

Fail CI in cases such as:

- removal of a `stable` export;
- incompatible signature change;
- change to a public type;
- accidental change to an enum or required field;
- accidental exposure of an internal module.

The report should ignore `internal` and evaluate `experimental` separately.

### 13.2 Reference Mods

Create three to five example mods and keep them in the conformance suite:

1. **Focus Writer:** command, settings, project event, and CSS.
2. **Character Board:** new domain, piece reading, and project storage.
3. **Piece Status Renderer:** canvas renderer/slot with metadata.
4. **Vim Editor:** editor extension through the experimental CodeMirror path.
5. **Reading Timeline:** reading-order access and alternative visualization.

These mods are architectural test cases. It is not necessary to turn every internal feature into a first-party mod.

### 13.3 Compatibility Matrix

For every candidate build:

- run reference mods written for the previous API version;
- test a manifest with an incompatible version;
- test a missing capability;
- test activation and deactivation;
- test a mod that fails during `activate`;
- test errors in a UI renderer;
- test ID conflicts;
- test event ordering only where it is contractual;
- test data migration and persistence.

### 13.4 Semantic Tests

Type tests do not detect behavior changes. Write tests for:

- exact event emission timing;
- behavior when a project opens partially and fails;
- `flush` consistency behavior;
- mutation results in a conflict;
- operation cancellation, if hooks are introduced;
- subscription cleanup;
- persistence after restart;
- behavior when a mod disappears while the workspace is open.

### 13.5 Visual Regression

Maintain reference screenshots for:

- canvas and pieces;
- file tree;
- editor;
- domain navigation;
- menus and bars with slots;
- default themes.

Visual regression should validate the base UI without mods and a small collection of mod combinations.

### 13.6 First-Party Features as References

Implementing some simple MosaicPlus features using the same contribution contract is a good way to test the API. However, I do not recommend migrating all navigation or the core to a plugin system before proving that the registries are suitable.

The rule should be: **enough dogfooding to validate the API, without turning the entire architecture into a plugin runtime**.

## 14. Performance and Resilience

### 14.1 Lazy Activation

Use activation events, for example:

- `onAppReady`;
- `onProjectOpen`;
- `onEditorReady`;
- `onCommand:<id>`;
- `onDomain:<id>`.

Do not load all mods before opening the main window. Manifest discovery and validation can happen early; the code only needs to be imported when the relevant event occurs and trust has been granted.

### 14.2 Activation Budget

Measure and record:

- import time;
- `activate` duration;
- number of listeners;
- number of contributions;
- memory usage, where measurable;
- exception frequency.

An activation timeout can detect a slow mod, but it cannot safely cancel all JavaScript that has already started on the same thread. The host can mark activation as failed, prevent new contributions, and enter safe mode on the next startup.

### 14.3 Failure Isolation

- `try/catch` at every lifecycle stage;
- an error boundary for each mod React component;
- logs isolated by `modId`;
- automatic removal of contributions after failure;
- repeated-failure counting;
- deactivation of mods that repeatedly fail during startup;
- safe mode accessible without depending on the normal UI.

### 14.4 Safe Mode

MosaicPlus should provide a startup mode that ignores all mods. This can be a command-line flag (`--disable-mods`) and a documented key combination.

Safe mode must:

- prevent imports of `main.js`;
- not load mod CSS;
- disable persisted contributions;
- allow the user to disable or remove the problematic mod;
- record why safe mode was activated.

---

## 15. Implementation Roadmap

The sequence below reduces risk and allows each phase to deliver value independently.

### Phase 0 — Audit and Architectural Decisions

**Objective:** confirm the assumptions in the code before building the host.

Tasks:

- review the actual Tauri version in `Cargo.lock`;
- audit `tauri.conf.json` and capabilities;
- enumerate registered commands and effective permissions;
- review the eight backend events mentioned;
- map the Structure, Versions, and Book domains;
- inventory store actions without exposing them;
- map `paths::layout` and `is_loadable_path`;
- document P1–P8;
- map components that could receive slots;
- review CSS tokens and the actual organization of CSS layers.

**Deliverable:** inventory document, threat model, and prioritized list of extension points.

### Phase 1 — Visual Foundation

**Objective:** allow CSS customization without executing third-party JavaScript.

Tasks:

- define public CSS tokens;
- create stable `data-mosaic-part` attributes;
- define cascade-layer order;
- migrate application styles into controlled layers;
- create a snippet loader/unloader;
- store theme preferences globally;
- implement validation and removal of mod CSS;
- add visual tests.

Initial example:

```css
@layer reset, vendor, app, mods, utilities;
```

**Attention:** normal styles outside any `@layer` have higher precedence than normal styles inside layers. Therefore, merely creating `@layer mods` does not guarantee that mod CSS will override all existing CSS. The project needs to organize base styles into layers or document the points where the cascade remains controlled by the core.

Reference: [MDN — CSS Cascade Layers](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/%40layer).

### Phase 2 — Internal Registries

**Objective:** decouple the UI from the fixed list of domains and commands.

Tasks:

- implement a command registry;
- implement a domain registry;
- implement a menu registry;
- implement a settings registry;
- migrate Structure, Versions, and Book to use the registry;
- add lifecycle management and `dispose`;
- keep internal contributions working before opening the API to third parties.

**Deliverable:** internal extension points, still without executing external packages.

### Phase 3 — SDK and Experimental Host API

**Objective:** create the minimum public contract.

Tasks:

- define `mosaic.v1` and custom models;
- create DTO-to-public-model converters;
- implement `ctx` and subscriptions;
- add commands, events, settings, and storage;
- create three reference mods;
- generate an API report in CI;
- publish the experimental SDK.

**Deliverable:** experimental API usable by local development mods.

### Phase 4 — Loader and Execution of Trusted Mods

**Objective:** install and execute local packages with explicit trust.

Tasks:

- validated manifest;
- global and project-level directories;
- local trust storage;
- safe mode;
- ESM loader;
- asset protocol or approved alternative;
- dedicated CSP;
- error and API-version logging;
- mod management UI.

**Deliverable:** trusted mod system, still with an experimental API.

### Phase 5 — Slots and Deep Integrations

**Objective:** allow deeper changes to the main UI.

Tasks:

- choose a small number of slots;
- define props and fallback behavior;
- add error boundaries;
- integrate CodeMirror through `Compartment`;
- formally decide the shared React component model;
- implement visual regression tests.

**Deliverable:** more powerful visual extensions, with limited and documented compatibility.

### Phase 6 — Promote the API to Stable

**Objective:** turn the API into a reliable public contract.

Criteria:

- public models do not leak DTOs;
- data migrations are established;
- reference mods work on previous and current builds;
- semantic tests cover events and persistence;
- deprecation policy is published;
- every operation is documented;
- no access to raw stores or `invoke`;
- safe mode has been tested;
- workspace trust policy is implemented.

### Phase 7 — Sandboxed Widgets and Distribution

**Objective:** allow untrusted-content widgets.

Tasks:

- iframe runtime with `sandbox="allow-scripts"`;
- validated and documented RPC;
- no direct Tauri access;
- reduced widget permissions;
- isolation tests;
- local package distribution;
- hash and integrity verification;
- package signing only when a distribution model with publisher identities exists.

There is no need for a marketplace or digital signatures to validate the first local version. A hash confirms package integrity, but does not prove who published the code.

---

## 16. Suggested Code Structure

One possible frontend separation:

```text
src/
└── mods/
    ├── host/
    │   ├── loader.ts
    │   ├── lifecycle.ts
    │   ├── manifest.ts
    │   ├── compatibility.ts
    │   ├── trust.ts
    │   └── safe-mode.ts
    ├── api/
    │   ├── v1/
    │   │   ├── index.ts
    │   │   ├── types.ts
    │   │   ├── errors.ts
    │   │   └── events.ts
    │   └── unstable/
    ├── adapters/
    │   ├── app.adapter.ts
    │   ├── project.adapter.ts
    │   ├── canvas.adapter.ts
    │   ├── book.adapter.ts
    │   └── editor.adapter.ts
    ├── registries/
    │   ├── commands.ts
    │   ├── domains.ts
    │   ├── menus.ts
    │   ├── slots.ts
    │   └── settings.ts
    ├── storage/
    │   └── storage.service.ts
    └── styles/
        └── mod-styles.ts
```

In the Rust backend:

```text
src-tauri/src/
└── modules/
    └── mods/
        ├── commands.rs
        ├── manifest.rs
        ├── package_store.rs
        ├── resolver.rs
        ├── protocol.rs
        ├── trust.rs
        └── storage.rs
```

The names and paths are suggestions. The final organization should follow the project's existing conventions.

---

## 17. Main Risks and Mitigation Decisions

| Risk | Consequence | Recommended mitigation |
|---|---|---|
| Malicious mod in the main webview | Same privileges as the frontend | Classify it as trusted; require explicit consent; do not promise sandboxing |
| Cloned project containing a mod | Unintentional code execution | Workspace Trust stored outside the repository; never auto-activate |
| Public API mirrors DTOs | Breakage during Rust refactors | Public models and adapters |
| Public API mirrors stores | Permanent dependency on internal state | Semantic operations and services |
| Direct React exposure | Framework/version coupling | Declarative in stable API; experimental React support if needed |
| CodeMirror exposure | Dependency coupling | Custom editor API; direct extension in experimental API |
| Generic hooks | Difficult ordering and semantics | Start with events; selective hooks |
| Too many slots | Component ossification | Short, versioned list |
| Hidden directory outside asset scope | Loading failure | Literal `.mosaicplus` scope and Unix tests |
| CSP incompatible with Blob | Dynamic import failure | Custom protocol and explicit CSP; test imports |
| Insecure URI protocol | Path traversal or reads outside package | Resolve IDs; canonicalize; block external symlinks |
| Activation failure | Instability or crash loop | Error boundaries, dispose, safe mode |
| Missing migration | Data written by mods becomes difficult to read | Establish migration before public writes |
| API too large too early | Permanent compatibility cost | Derive it from reference mods |
| Unlayered CSS | Snippets cannot override internal styles | Migrate app CSS into controlled layers |

---

## 18. Recommended Decisions

To avoid ambiguity during implementation, these are the recommended decisions for MosaicPlus:

1. **UI JavaScript mods are trusted by default**, never sandboxed by a manifest permission list.
2. **Project mods are not activated automatically.** The workspace must be explicitly trusted on the local device.
3. **Trust is stored outside the project**, linked to the workspace, mod, and approved content.
4. **The public API is a semantic facade**, not a mirror of stores, Tauri commands, or Rust DTOs.
5. **CSS and declarative registries come before hooks and component replacement.**
6. **The first SDK does not expose Zustand or React as a stable contract.**
7. **Direct CodeMirror access starts as experimental**, with the shared version declared.
8. **The API starts as experimental** and is promoted to stable only after reference mods and compatibility tests.
9. **The backend validates sensitive operations.** Confirmation cannot depend on a boolean sent by the mod.
10. **The mod system uses dedicated services for `.mosaicplus/`**, preserving the directory's current protection.
11. **Canvas migration must be resolved before allowing public canvas writes.**
12. **The loading protocol requires explicit scope and CSP.** The security policy must not remain open just to make `import()` easier.
13. **Safe mode is a requirement of the first JavaScript version**, not a future feature.
14. **The API must not provide generic hooks over all stores.**
15. **Distribution should start with local packages.** Marketplace, signing, and automatic updates are later phases.

---

## 19. Acceptance Checklist for the First Experimental Release

### Packages and Trust

- [ ] `mod.json` is validated before execution.
- [ ] `manifestVersion` is separate from `apiVersion`.
- [ ] IDs are namespaced and collision-free.
- [ ] Internal paths prevent traversal and symlink escape.
- [ ] Global and workspace mods have clearly separated origins.
- [ ] A cloned project does not execute a mod without local approval.
- [ ] A change in the package hash invalidates previous approval.

### Runtime

- [ ] Loader has explicit states.
- [ ] Activation is lazy.
- [ ] `activate` has error handling.
- [ ] `dispose` removes listeners, commands, styles, and contributions.
- [ ] A mod failure does not crash the application.
- [ ] Safe mode is available through the command line and an alternative startup method.

### API

- [ ] Mods do not import internal files.
- [ ] Public types do not expose Rust DTOs.
- [ ] No Zustand store is public.
- [ ] Data operations have asynchronous semantics.
- [ ] Events document timing, payload, and ordering.
- [ ] Errors have stable codes and allow new values.
- [ ] Capabilities can be queried at runtime.
- [ ] An API report is generated in CI.

### Tauri Security

- [ ] Actual capabilities have been audited.
- [ ] Custom commands have been audited and restricted where possible.
- [ ] No per-script permission model is assumed.
- [ ] Asset scope or URI protocol serves only authorized package files.
- [ ] The `.mosaicplus` directory is explicitly handled in the asset scope, if used.
- [ ] Production CSP is defined and tested.
- [ ] Remote scripts and dependencies are not loaded.
- [ ] Sandboxed widget RPC has schemas and an allowlist.
- [ ] Sensitive operations are protected in the backend.

### Data and Compatibility

- [ ] Global data, workspace data, and cache are separated.
- [ ] Settings values are independent of the manifest.
- [ ] Storage has a per-mod namespace and size limit.
- [ ] Canvas migration is defined before public writes.
- [ ] Reference mods run on the current build.
- [ ] An incompatible old mod receives an informative error.

---

## 20. Conclusion

The mod system should be built as a small, deliberately limited platform, not as a script-injection mechanism. The goal is not to allow mods to know the entire structure of MosaicPlus; it is to allow them to make substantial changes through a small set of well-defined contracts.

The architecture that best serves this goal combines:

- public CSS based on stable tokens and attributes;
- declarative registries for commands, domains, and menus;
- a semantic, versioned Host API;
- adapters that isolate the contract from internal frontend and backend changes;
- trusted JavaScript mods for deep extensions;
- iframe widgets for untrusted content;
- storage separated by scope;
- Workspace Trust to prevent automatic execution of code from repositories;
- compatibility and semantic tests from the beginning.

The most important product decision is to accept that mods capable of changing the main webview are trusted and powerful code. MosaicPlus must not disguise this reality with declarative permissions that do not constitute a sandbox.

The most important architectural decision is to keep the public API independent of internal details. This requires an initial investment in registries, custom types, and adapters, but prevents every UI, store, or IPC command refactor from becoming a breaking change for the mod community.

**The recommended implementation order is: audit the current state → visual contract → internal registries → experimental SDK → trusted loader → slots and editor → API stabilization → sandboxed widgets and distribution.**

---

## References Consulted

All references below were consulted on **December 5, 2026**. The version actually used by MosaicPlus must be confirmed in the lockfile before implementation.

### Tauri 2

1. [Tauri — Capabilities](https://v2.tauri.app/security/capabilities/) — association of permissions with windows and webviews, capability combination, and configuration.
2. [Tauri — Permissions](https://v2.tauri.app/security/permissions/) — permissions, commands, and scopes.
3. [Tauri — Runtime Authority](https://v2.tauri.app/security/runtime-authority/) — authorization of IPC calls at runtime.
4. [Tauri — Asset Protocol Scope](https://v2.tauri.app/security/asset-protocol/) — file scope, globs, hidden directories, and `requireLiteralLeadingDot`.
5. [Tauri — Content Security Policy](https://v2.tauri.app/security/csp/) — CSP, hashes, nonces, and configuration.
6. [Tauri — Isolation Pattern](https://v2.tauri.app/concept/inter-process-communication/isolation/) — interception and validation of IPC messages.
7. [docs.rs — tauri 2.13.0, RuntimeCapability](https://docs.rs/tauri/latest/tauri/ipc/trait.RuntimeCapability.html) — availability of capabilities at runtime.
8. [docs.rs — tauri 2.13.0, CapabilityBuilder source](https://docs.rs/tauri/latest/src/tauri/ipc/capability_builder.rs.html) — programmatic construction of capabilities.
9. [docs.rs — tauri::Builder](https://docs.rs/tauri/latest/tauri/struct.Builder.html) — URI scheme protocol registration and platform details.
10. [docs.rs — tauri::Plugin Builder](https://docs.rs/tauri/latest/tauri/plugin/struct.Builder.html) — protocol registration and webview creation limitations.

### Frontend and Extensibility

11. [CodeMirror 6 — Reference Manual](https://codemirror.net/docs/ref/) — extensions and `Compartment`.
12. [MDN — CSS `@layer`](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/%40layer) — layer ordering and cascade precedence.
13. [MDN — iframe sandbox](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/iframe) — sandbox flags and risks of `allow-scripts` combined with `allow-same-origin`.
14. [MDN — `postMessage`](https://developer.mozilla.org/en-US/docs/Web/API/Window/postMessage) — communication between contexts.
15. [VS Code — Contribution Points](https://code.visualstudio.com/api/references/contribution-points) — declarative contributions through a manifest.
16. [VS Code — Extension Host](https://code.visualstudio.com/api/advanced-topics/extension-host) — runtime separation and lazy activation.
17. [VS Code — Proposed API](https://code.visualstudio.com/api/advanced-topics/using-proposed-api) — separation between experimental and stable APIs.

### Project Material

18. User-provided message containing the initial research on the MosaicPlus JS/CSS mod system.
19. User-provided document: **“Public Mod API: Stability in the Face of Frontend and Backend Changes”**, dated December 5, 2026.

---

## Signature

**ChatGPT (GPT-6)**  
Technical analysis and architectural organization  
**December 5, 2026**

*This document is a research report and implementation proposal. It does not represent a source-code audit, a formal security guarantee, or an implementation already completed in MosaicPlus.*
