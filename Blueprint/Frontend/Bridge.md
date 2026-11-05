# frontend backend bridge

  

TypeScript API for the React frontend to call the Rust/Tauri backend. It mirrors the command names, argument names, DTOs, error format, and event names currently defined under `src/modules/ipc` in `mosaicplus-backend`.

  

## Install

  

From the frontend project root:

  

```sh

npm install @tauri-apps/api@^2

```

  

Copy `src/lib/backend/` into the frontend at the same path, or extract this package and merge its `src/` directory into the frontend source tree.

  

## Usage

  

```ts

import { backend } from "@/lib/backend";

  

const project = await backend.project.open("/home/user/books/my-book");

const files = await backend.files.list();

const content = await backend.files.read("chapters/opening.md");

  

await backend.files.write("chapters/opening.md", `${content}\n`);

await backend.project.flush();

  

const status = await backend.git.status();

```

  

The `@/` alias is illustrative. Adjust the import to match the frontend's TypeScript path aliases.

  

## Backend events

  

Use `listenBackendEvents` in a React effect. It resolves after all requested listeners are installed and returns a cleanup function.

  

```tsx

import { useEffect } from "react";

import { listenBackendEvents } from "@/lib/backend";

  

export function ProjectEventBridge() {

useEffect(() => {

let cleanup: (() => void) | undefined;

let cancelled = false;

  

void listenBackendEvents({

"file:saved": ({ path }) => {

console.info("Saved:", path);

},

"file:external-change": ({ path, kind }) => {

console.info("External change:", path, kind);

},

"file:conflict": ({ path, kind }) => {

console.warn("File conflict:", path, kind);

},

"project:dirty-changed": ({ count }) => {

console.info("Pending writes:", count);

},

"project:uncommitted-changed": ({ count }) => {

console.info("Uncommitted files:", count);

},

"project:tree-changed": () => {

console.info("Project tree changed");

},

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

  

Individual listeners are also available:

  

```ts

import { onBackendEvent } from "@/lib/backend";

  

const unlisten = await onBackendEvent("project:tree-changed", () => {

// Refresh the visible tree.

});

  

// Later:

unlisten();

```

  

## Errors

  

Every command rejects with an `Error`. Errors serialized by Rust are converted to `MosaicBackendError`, preserving `code` and `details`.

  

```ts

import { MosaicBackendError, backend } from "@/lib/backend";

  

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

  

- Tauri command arguments are passed using JavaScript camelCase where the Rust command parameter is snake_case, for example `authorName`, `authorEmail`, and `dest`.

- `ExportOptions` fields remain snake_case because they are fields inside the Rust-deserialized `opts` object.

- Project-relative paths are represented as strings. The Rust backend validates them.

- `git_clone`, `git_push`, and `git_pull` currently use `GitAuth::None` in the Rust IPC implementation; this bridge does not expose credentials that the backend commands do not accept.

- Event payloads use the serialized `DomainEvent` discriminator (`type`) and the event channel names from `ipc/events.rs`.

- `modified_ms` is a Unix timestamp in milliseconds. Git commit timestamps are Unix seconds.