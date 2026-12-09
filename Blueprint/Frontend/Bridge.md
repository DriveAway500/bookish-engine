# Frontend ⇄ backend bridge

`src/backend/` is the TypeScript API the React frontend uses to call the Rust/Tauri backend. It mirrors the command
names, argument names, DTOs, error format and event names defined under `src/modules/ipc` in the Rust crate. It is the
**source of truth for the wire format**: the Rust types are written to match it and `src-tauri/tests/contract.rs`
reads these files directly and fails when they drift.

```text
src/backend/
├── commands.ts   # projectApi, fileApi, canvasApi, gitApi, exportApi and the `backend` namespace
├── events.ts     # onBackendEvent, listenBackendEvents
├── types.ts      # DTOs, error codes, event map
├── errors.ts     # MosaicBackendError, normalizeBackendError
├── invoke.ts     # invokeBackend (thin wrapper over Tauri's invoke)
└── index.ts
```

Components do not import it directly: stores and hooks do (see the layer rules in `Front-Doc.md`).

## Usage

```ts
import { backend } from "@/backend";

const project = await backend.project.open("/home/user/books/my-book");
const files = await backend.files.list();
const content = await backend.files.read("chapters/opening.md");

await backend.files.write("chapters/opening.md", `${content}\n`);
await backend.project.flush();

const status = await backend.git.status();
```

The namespaces are `backend.project`, `backend.files`, `backend.canvas`, `backend.git` and `backend.export`; the same
objects are exported individually as `projectApi`, `fileApi`, `canvasApi`, `gitApi` and `exportApi`.

### Git remotes and synchronization

`gitApi.remoteConfig()` returns the repository's configured remotes and the backend-resolved MosaicPlus default:

```ts
interface GitRemote {
  name: string;
  url: string;                  // sanitized for display
  contains_credentials: boolean; // true when user info or secret data was removed
}

interface GitRemoteConfig {
  remotes: GitRemote[];
  explicit_default: string | null;
  effective_default: string | null;
  default_is_valid: boolean;
}
```

The bridge exposes `gitApi.addRemote(name, url)`, `setRemoteUrl(name, url)`, `removeRemote(name)` and
`setDefaultRemote(name)`. These mutate only the active repository's local Git configuration. Remote definitions are
managed by Git; the explicit MosaicPlus default is stored under `mosaicplus.defaultRemote` in that repository's
`.git/config`, never in browser storage or the user's global Git config. Removing the selected remote clears that
entry; `origin` then becomes the effective default if it remains configured.

The backend is authoritative for synchronization. `gitApi.push()` and `gitApi.pull()` take no remote argument and
resolve the effective default at operation time: a valid explicit `mosaicplus.defaultRemote`, otherwise the legacy
`origin` fallback when no explicit value exists. A missing remote blocks synchronization. A dangling explicit value
is an error and does not fall back to `origin`.

Push sends the current local branch to the same branch name on the selected remote and does not rewrite branch
tracking. Pull fetches from the selected transport remote, but chooses the branch to integrate from the current
branch's `branch.<name>.merge` configuration when present. The configured `branch.<name>.remote` does not override the
selected transport. If no merge reference is set, the current local branch name is the deterministic target. The
fetched ref is stored as `refs/remotes/<selected-remote>/<merge-target>`; pull fast-forwards or merges that ref while
leaving branch tracking configuration untouched. Git status continues to report its configured upstream separately.

The current IPC path uses `GitAuth::None` and does not provide a credential settings UI or secure credential store.
New URLs with passwords in scheme user-info, credential query parameters, or non-empty fragments are rejected.
Username-only SSH URLs such as `ssh://git@host/org/repo` and SCP-style URLs such as `git@host:org/repo` remain
supported; usernames are redacted before URLs reach the frontend. Existing remotes are not modified when the Settings
page opens, and secret query/fragment data is also redacted. The application does not store tokens, passwords, or
private-key contents in UI preferences.

### Canvases, including the project root

Every folder can have a canvas, and so can the **project root**, whose folder name is the empty string:

```ts
const meta = await backend.canvas.load("");          // root canvas; NOT_FOUND until it is first saved
await backend.canvas.save("", { ...meta, pieces });  // pieces are the root's direct children
const flow = await backend.canvas.readingOrder("");  // ReadingOrderReport for the Book domain
```

`readingOrder(folder)` returns `{ paths, warnings, edge_resolutions }`: the generated reading order, graph warnings
(`branch`, `merge`, `disconnected_components`, `cycle_broken`, …) and, per connection, whether its ordering was
`respected` or `overridden` (with a `reason`). It works even when the folder has no saved canvas.

### Where the app's own files live

The backend keeps canvases in `.mosaicplus/canvases/…` and the frontend keeps the Book settings in
`.mosaicplus/book.json`. The constants and helpers are in `src/lib/paths.ts`: `APP_DIR`, `BOOK_FILE`,
`canvasFilePath(folder)`, `isAppPath(path)`, `canvasFolders(tree)`. The backend never lists `.mosaicplus/` in
`project_tree` / `file_list` and rejects renaming, deleting or creating folders inside it.

## Backend events

Use `listenBackendEvents` in a React effect. It resolves after all requested listeners are installed and returns a
cleanup function. In this application the only subscriber is `app/EventsBridge.tsx`.

```tsx
import { useEffect } from "react";
import { listenBackendEvents } from "@/backend";

export function ProjectEventBridge() {
  useEffect(() => {
    let cleanup: (() => void) | undefined;
    let cancelled = false;

    void listenBackendEvents({
      "file:saved": ({ path }) => console.info("Saved:", path),
      "file:save-failed": ({ path, kind, message }) => console.warn("Save failed:", path, kind, message),
      "file:external-change": ({ path, kind }) => console.info("External change:", path, kind),
      "file:conflict": ({ path, kind }) => console.warn("File conflict:", path, kind),
      "project:dirty-changed": ({ count }) => console.info("Pending writes:", count),
      "project:uncommitted-changed": ({ count }) => console.info("Uncommitted files:", count),
      "project:tree-changed": () => console.info("Project tree changed"),
      "project:resync": () => console.info("Event queue overflowed: reload everything"),
    }).then((stop) => {
      if (cancelled) stop();
      else cleanup = stop;
    });

    return () => {
      cancelled = true;
      cleanup?.();
    };
  }, []);

  return null;
}
```

Individual listeners are also available through `onBackendEvent(name, handler)`, which resolves to an `unlisten`
function. Note that events can also concern app files: a change of `.mosaicplus/book.json` or of a canvas file arrives
as `file:external-change` with that path, which is how external edits (for example a `git pull`) reach the stores.

## Errors

Every command rejects with an `Error`. Errors serialized by Rust are converted to `MosaicBackendError`, preserving
`code` and `details`. The codes are `IO`, `INVALID_PATH`, `INVALID_METADATA`, `NOT_FOUND`, `ALREADY_EXISTS`,
`UNSUPPORTED`, `GIT`, `CONFLICT`, `NOT_A_PROJECT`, `NO_PROJECT_OPEN`, `AUTH_REQUIRED`, `EXPORT` and `INTERNAL`.

```ts
import { MosaicBackendError, backend } from "@/backend";

try {
  await backend.files.read("missing.md");
} catch (error) {
  if (error instanceof MosaicBackendError) {
    console.error(error.code, error.message, error.details);
  } else {
    console.error(error);
  }
}
```

## Contract notes

- Tauri command arguments are passed using JavaScript camelCase where the Rust command parameter is snake_case, for
  example `authorName`, `authorEmail` and `dest`.
- `ExportOptions` fields remain snake_case because they are fields inside the Rust-deserialized `opts` object. Its
  `ordering` is `"connections"` (default), `"spatial"`, `"alphabetical"` or `"reading_flow"`; a folder source may be
  the project root (`""`).
- Project-relative paths are strings validated by the backend. `""` means the project root wherever a *folder* is
  expected (`files.list`, every `canvas.*` call, an export folder) and is invalid elsewhere.
- `git_clone`, `git_push` and `git_pull` currently use `GitAuth::None` in the Rust IPC implementation; the bridge
  does not expose credentials. Push and pull resolve the repository's MosaicPlus default remote in the backend.
- Event payloads use the serialized `DomainEvent` discriminator (`type`) and the channel names from `ipc/events.rs`.
- `modified_ms` is a Unix timestamp in milliseconds. Git commit timestamps are Unix seconds.
- To add or change a command: edit `commands.ts` and `types.ts`, then the Rust side; `contract.rs` checks command
  names, argument names, JSON keys, enum values, error codes, event tags and the `.mosaicplus/` layout constants.
