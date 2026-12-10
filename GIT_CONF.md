# Task: Git Settings Integration (MosaicPlus)

## Goal

Implement a complete Git configuration section inside the existing floating Settings window under `src/shared/settings-window`.

The implementation must integrate with the existing application architecture, reuse its established UI patterns, and expose repository-level Git configuration without introducing unnecessary abstractions or duplicating state.

Work autonomously from architecture analysis through implementation and testing. Do not ask questions or wait for confirmation. When an implementation detail is ambiguous, inspect the existing code, follow established project conventions, choose the most predictable behavior, and document any consequential decisions.

Do not create a separate settings dialog, a new top-level menu entry, or an independent Git settings system.

---

## 1. Analyze the Existing Architecture First

Before changing code, inspect the relevant frontend, backend, IPC, Git, and settings implementations.

The following architecture is already established:

- The floating Settings window is implemented under `src/shared/settings-window`.
- Its navigation, search, pages, groups, rows, and generic controls are shared components.
- `src/settings/registry.ts` is the source of truth for generic settings navigation and search.
- `src/settings/service.ts` and `src/settings/useSettings.ts` bind generic settings to persisted preferences.
- `src/state/uiConfig.ts` persists user-level UI preferences in local storage as `mosaicplus.ui`.
- Commit author name and email already exist in `uiConfig`.
- Project-specific Git state is accessed through the active project and the backend bridge.
- Frontend Git commands are exposed through `src/backend/commands.ts`.
- Rust Git IPC handlers are located in `src-tauri/src/modules/ipc/commands/git.rs`.
- The project abstraction is under `src-tauri/src/modules/project`.
- The Git backend contract is defined in `src-tauri/src/modules/git/backend.rs`.
- The Git implementation uses `git2` in `src-tauri/src/modules/git/git2_impl.rs`.
- Push and pull currently default to the remote named `origin`.
- The current IPC path passes `GitAuth::None`, despite the Git layer already having an authentication abstraction.

Inspect the actual implementations before introducing new commands, types, hooks, or components.

Preserve established naming, serialization, error handling, command registration, project access, and testing conventions.

Do not replace existing abstractions merely to accommodate this feature.

---

## 2. Settings UI Integration

Implement a Git page inside the existing floating Settings window.

### Navigation

- Add Git to the existing settings navigation.
- Follow the current category and subcategory conventions.
- Make the page discoverable through the existing global Settings search.
- Search should recognize relevant terms such as Git, repository, remote, origin, push, and pull.
- Do not add fake generic settings entries just to make the Git page appear in navigation or search.

If necessary, extend the existing navigation metadata so a page can be searchable without requiring every control on that page to be represented by the generic settings value model.

### Presentation

Reuse the existing Settings window's:

- Visual language and spacing.
- Page headings and descriptions.
- Grouping conventions.
- Labels and control styles.
- Focus behavior and keyboard accessibility.
- Loading, validation, and error presentation patterns.

Keep the Git page visually consistent with the other settings pages.

Do not introduce a different design system or duplicate generic controls that already exist.

### Component boundaries

Git-specific asynchronous operations must remain isolated from the generic settings infrastructure.

Implement the repository-dependent UI in a dedicated Git settings page, component, or hook under `src/shared/settings-window`.

Compose it into the existing Settings dialog.

Do not force repository-dependent operations into:

- `uiConfig`.
- `settingsService`.
- The generic `SettingValue` model.

Ordinary synchronous preferences should continue using the existing generic settings infrastructure.

### Project availability

When no project is open:

- Keep global commit identity settings available.
- Disable repository-specific controls.
- Display a concise explanation that opening a project is required to configure repository remotes.

The page must also handle project switching correctly. An asynchronous response belonging to a previously active project must never overwrite the state of the currently active project.

---

## 3. Git Settings and Persistence

The Git page must expose two distinct categories of configuration.

### 3.1. User-level commit identity

Expose the existing commit author name and email settings.

Preserve their current storage location, behavior, and integration with commit creation.

These values remain user-level preferences stored in `mosaicplus.ui`.

Do not migrate them into repository configuration or create a second source of truth.

Make their scope clear in the UI: they represent the user's default commit identity, not repository-specific Git identity.

Changing either value must preserve existing behavior throughout the application.

### 3.2. Repository-level remote configuration

Remote configuration belongs to the repository and must be persisted in its Git configuration.

Use the repository's `.git/config` through the Git backend.

Do not duplicate remotes or the selected default remote in Zustand UI preferences or browser local storage.

The Git backend is the source of truth.

---

## 4. Remote Management

Provide complete remote management for the active repository.

### Remote listing

Display all configured remotes.

Each entry must expose:

- Remote name.
- Remote URL, sanitized before reaching the frontend.
- Whether it is the currently selected effective default remote.

Support repositories containing zero, one, or multiple remotes.

### Adding a remote

Allow the user to provide a remote name and URL.

Requirements:

- Reject empty names and URLs.
- Reject invalid remote names.
- Reject duplicate names.
- Validate URLs using Git-compatible validation rather than an unnecessarily restrictive HTTP-only regular expression.
- Preserve support for normal Git URL formats, including HTTPS, SSH/SCP-style URLs, and valid local repository paths.
- Reject newly entered URLs containing embedded authentication credentials.
- Present actionable validation and backend errors.

Do not silently normalize an invalid remote into a different name or URL.

### Editing a remote

Allow the user to change an existing remote's URL.

Remote names do not need to be editable.

Changing a URL must update the repository's Git configuration through the backend.

Do not perform a remove-and-recreate operation unless required by the existing Git abstraction.

If an existing remote contains embedded credentials, its displayed URL must be sanitized. Saving a replacement URL must clearly communicate that the original URL will be replaced.

Opening the page must never modify existing remote configuration.

### Removing a remote

Allow the user to remove a remote.

Require a confirmation step before the destructive operation.

After successful removal:

- Refresh the displayed remote list.
- Reconcile the default remote configuration.
- Ensure subsequent push and pull operations cannot use the removed remote.

Do not silently ignore backend failures.

---

## 5. Default Remote Semantics

Implement an explicit MosaicPlus default remote.

This setting determines which remote MosaicPlus uses for subsequent push and pull operations.

### Persistence

Store the selected remote name inside the repository's `.git/config`, under a MosaicPlus-specific configuration key.

Use a namespaced configuration entry, for example:

```ini
[mosaicplus]
    defaultRemote = origin
```

Do not modify Git's global configuration or overwrite unrelated Git settings.

Do not change branch tracking configuration merely because the user changes the MosaicPlus default remote.

### Resolution rules

Implement one authoritative default-remote resolution mechanism in the backend.

Use the following rules:

1. If an explicit MosaicPlus default remote is configured and exists, use it.
2. If no explicit default has been configured and `origin` exists, use `origin` as the backward-compatible fallback.
3. If no explicit default exists and `origin` does not exist, no default remote is available.
4. If an explicit default is configured but the corresponding remote no longer exists, treat the repository configuration as inconsistent. Report the problem instead of silently falling back to `origin`.

The distinction between an absent default and an invalid explicit default must be preserved.

The frontend must be able to distinguish an explicitly configured default from the backward-compatible `origin` fallback.

### Changing the default

Allow the user to select any configured remote as the default.

Only valid, existing remotes can be selected.

Persist the selection immediately through the backend.

The next push or pull operation must use the updated selection without requiring the project to be reopened.

### Removing the default remote

Handle the removal of the currently selected default explicitly.

- If the selected default is removed and `origin` still exists, return to the `origin` fallback.
- If neither the selected default nor `origin` exists, leave the repository without an effective default.
- If the user removes `origin` while another explicit default exists, preserve the explicit default.
- Do not leave a dangling MosaicPlus configuration entry pointing to a remote that was removed.

The UI must reflect the resulting state immediately after a successful operation.

---

## 6. Push and Pull Integration

Integrate default-remote resolution into the actual backend synchronization path.

Do not implement default-remote selection exclusively in the frontend.

### Backend authority

Push and pull must use the same authoritative backend mechanism to resolve the effective remote.

The frontend must not be responsible for deciding which remote is ultimately used.

This avoids stale frontend state and duplicated selection logic.

### Push behavior

- Use the effective MosaicPlus default remote as the transport remote.
- Preserve the existing push implementation's branch and refspec behavior wherever possible.
- Preserve existing synchronization reports, errors, and post-operation Git status refresh.
- Do not modify branch tracking configuration as a side effect of selecting a default remote.

### Pull behavior

- Use the effective MosaicPlus default remote as the fetch transport.
- Preserve the existing local branch and merge behavior wherever possible.
- Resolve the remote branch to integrate using the current branch's configured merge reference when available.
- Do not let a different `branch.<name>.remote` silently override the selected MosaicPlus transport remote.
- If the current branch has no usable merge target and no deterministic target can be derived, report an actionable error rather than guessing or integrating an unrelated branch.
- Do not rewrite `branch.<name>.remote` or `branch.<name>.merge` merely because the default remote changes.

Document the exact interaction between the selected remote, branch upstream information, fetch refspecs, and pull merge target, following the actual behavior of the existing implementation.

Add tests for branches whose configured upstream remote differs from the MosaicPlus default remote.

### Missing remote

If no effective default remote is available:

- Block push and pull before initiating network operations.
- Return an actionable error indicating that a remote must be configured.
- Do not attempt a connection using a hard-coded `origin`.

Do not add automatic push, pull, fetch, or other network activity when settings change.

All network operations must remain explicit and user-initiated.

---

## 7. Credential and URL Security

Remote URLs must not expose embedded authentication credentials.

Never persist newly supplied credentials inside remote URLs.

Never store tokens, passwords, or private-key contents in browser local storage or ordinary UI preferences.

### Existing URLs

Existing repositories may already contain URLs with embedded credentials.

Handle them without modifying their configuration automatically.

The backend must sanitize URLs before returning them to the frontend.

At minimum:

- Remove embedded user information from displayed URLs.
- Redact authentication tokens or secrets present in URL components.
- Never include unsanitized URLs in frontend-facing error messages or logs.
- Do not expose the original URL through a secondary DTO field.

If an existing URL contains embedded credentials, expose a non-sensitive indicator so the frontend can explain that its displayed URL has been sanitized.

Changing such a URL must be an intentional user action.

### Authentication

Do not implement a new credential storage system as part of this task.

Continue using the existing Git authentication path.

If authentication fails, report an actionable error explaining that the configured Git authentication mechanism could not authenticate the operation.

Credential helpers and OS-backed secure storage can be implemented separately if the architecture later requires them.

Do not introduce an insecure credential workaround to make push or pull appear functional.

---

## 8. Layered Implementation

Maintain the existing architecture and keep responsibilities explicit.

### Settings presentation layer

Location: `src/shared/settings-window`

Responsibilities:

- Git page navigation and search integration.
- Remote list presentation.
- Remote creation, editing, and deletion.
- Default remote selection.
- User-level commit identity presentation.
- Loading, validation, success, and error states.
- Confirmation dialogs for destructive operations.
- Proper handling of missing projects and project switching.

Keep Git-specific asynchronous behavior out of generic settings rows.

### Frontend bridge layer

Location: `src/backend/commands.ts` and relevant frontend types.

Add typed operations for:

- Listing remotes and the effective default state.
- Adding a remote.
- Updating a remote URL.
- Removing a remote.
- Selecting a default remote.

Follow the existing command invocation and DTO conventions.

Use the existing active-project state and backend bridge.

Do not introduce another repository configuration store in Zustand.

Mutations must refresh or update the relevant page state after successful completion.

Prevent stale asynchronous responses from replacing state belonging to a different active project.

### Rust IPC and project layer

Locations:

- `src-tauri/src/modules/ipc/commands/git.rs`
- `src-tauri/src/modules/project/mod.rs`

Add narrowly scoped IPC commands.

Delegate repository operations through the existing project abstraction.

Follow established conventions for:

- Command registration.
- Project lookup.
- Error propagation.
- Serialization.
- Return types.

Do not access `git2` repositories directly from presentation-oriented IPC handlers.

### Git backend layer

Locations:

- `src-tauri/src/modules/git/backend.rs`
- `src-tauri/src/modules/git/git2_impl.rs`

Extend the `GitBackend` contract for remote inspection and configuration management.

Implement the operations in the Git2 backend.

Keep repository configuration access behind this abstraction.

The backend must also own default-remote resolution so push, pull, and settings queries share the same rules.

Do not duplicate remote resolution logic in IPC handlers.

### Persistence boundary

- User-level identity remains in `mosaicplus.ui`.
- Remote definitions remain in repository Git configuration.
- The explicit MosaicPlus default remote remains in repository Git configuration.
- Temporary UI state remains in the frontend component or hook.

Each value must have one authoritative persistence location.

---

## 9. Frontend State and Error Handling

The Git settings page must implement explicit asynchronous states.

At minimum, support:

- Initial loading.
- Empty remote list.
- Loaded remote list.
- Add/edit validation.
- Mutation in progress.
- Successful mutation.
- Backend failure.
- Missing or inconsistent default configuration.

Avoid optimistic updates that can leave the UI inconsistent with the repository after a failed mutation.

After a mutation succeeds, refresh the backend state or apply a result returned by the backend that is authoritative.

Prevent concurrent mutations from corrupting displayed state.

When the active project changes:

- Invalidate or discard responses from the previous project.
- Load the new project's Git configuration.
- Never display remotes from the previous project while presenting the new project as active.

Follow existing frontend conventions rather than introducing unnecessary global state or a new state management library.

---

## 10. Tests

Add tests that verify actual behavior, not merely command registration.

### Rust backend tests

Use temporary Git repositories.

Cover:

**Remote management**
- Listing zero remotes.
- Listing one remote.
- Listing multiple remotes.
- Adding a remote.
- Updating a remote URL.
- Removing a remote.
- Duplicate names.
- Invalid names.
- Invalid or empty URLs.
- Missing remotes.
- Preservation of unrelated Git configuration.

**Default remote**
- Explicit default selection.
- Persistence after reopening the repository.
- `origin` fallback when no explicit default exists.
- No default when neither an explicit setting nor `origin` exists.
- Invalid explicit default.
- Removal of the selected default.
- Removal of `origin` while another explicit default exists.
- Changing the default without modifying branch tracking configuration.

**Synchronization**
- Push uses the effective default remote.
- Pull uses the effective default remote.
- Changing the default affects the next operation.
- Missing remotes block synchronization.
- Branches tracking a different remote are handled according to the documented behavior.
- Invalid or missing pull targets produce actionable errors.

**Security**
- Existing URLs containing embedded credentials are sanitized.
- Authentication secrets do not appear in returned DTOs or errors.
- Newly supplied URLs containing embedded credentials are rejected.
- Sanitization does not modify existing repository configuration.

### Frontend tests

Add or update bridge and contract tests for:

- Correct command names and arguments.
- Correct serialized DTOs.
- Remote listing.
- Add/edit/remove operations.
- Default remote selection.
- Backend error propagation.
- Empty project state.
- Empty remote state.
- Loading and mutation states.
- Project switching during pending requests.
- Refreshing state after mutations.
- Settings navigation and search integration.

Follow existing testing tools and conventions. Do not introduce a separate testing framework for this feature.

---

## 11. Compatibility Requirements

The implementation must preserve existing behavior outside the scope of this feature.

Explicitly verify:

- Repository opening and project switching.
- Repository cloning.
- Commit creation.
- Existing author name and email behavior.
- Existing Git status refresh.
- Existing push and pull reports.
- Existing error presentation.
- Existing Settings navigation and search.
- Existing UI preference persistence.

Do not introduce automatic synchronization.

Do not silently migrate existing settings.

Do not modify unrelated Git functionality.

Do not break existing repositories that only have the conventional `origin` remote.

---

## 12. Documentation

Update the relevant bridge and backend documentation, including `Blueprint/Frontend/Bridge.md` where appropriate.

Document:

- New IPC commands and DTOs.
- Remote management operations.
- Repository-level persistence.
- The `mosaicplus.defaultRemote` configuration key.
- Explicit default resolution and `origin` fallback behavior.
- Behavior when a configured default remote no longer exists.
- Push and pull remote selection.
- Interaction with branch tracking and merge references.
- Credential limitations and URL sanitization.

Documentation must describe the implemented behavior, not an intended behavior that differs from the code.

---

## 13. Implementation Rules

- Analyze existing code before modifying it.
- Prefer extending existing abstractions over creating parallel systems.
- Keep changes scoped to the Git Settings feature and the synchronization paths it necessarily affects.
- Avoid unnecessary dependencies.
- Avoid duplicated state and duplicated business logic.
- Use typed interfaces and explicit error handling.
- Keep backend repository operations behind `GitBackend`.
- Do not use local storage for repository configuration.
- Do not introduce insecure credential handling.
- Do not suppress errors to make the UI appear successful.
- Do not leave dead code, unused commands, or obsolete hard-coded remote selection logic.
- Do not weaken existing tests or remove existing functionality to satisfy new tests.

When an existing architectural constraint conflicts with a requirement, resolve the conflict using the smallest compatible change and document the decision.

---

## 14. Completion Criteria

Consider the implementation complete only when:

1. Git appears in the existing Settings navigation and search.
2. Global commit identity remains functional and retains its existing persistence.
3. Repository remotes can be listed, added, edited, and removed.
4. Multiple remotes are supported.
5. Default remote selection is persisted in repository Git configuration.
6. Existing repositories retain backward compatibility through the `origin` fallback.
7. Invalid explicit defaults are handled without silent fallback.
8. Push and pull resolve the effective remote through the backend.
9. Branch tracking and pull merge behavior remain deterministic and documented.
10. No-project and no-remote states are handled correctly.
11. Embedded credentials never reach the frontend or ordinary logs.
12. Existing functionality remains intact.
13. Relevant Rust and frontend tests pass.
14. Bridge and backend documentation reflects the final implementation.
15. No unrelated architectural changes or dead code are introduced.

At the end, provide a concise implementation report describing:

- The files and architectural layers changed.
- The commands and DTOs introduced.
- The default-remote resolution behavior.
- How push and pull interact with branch tracking.
- Security decisions.
- Tests executed and their results.
- Any remaining limitations.

Do not claim that a test passed unless it was actually executed successfully.