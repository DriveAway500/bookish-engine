import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  BackendEventHandler,
  BackendEventMap,
  BackendEventName,
} from "./types";

/** Subscribe to one backend event. The returned function removes the listener. */
export function onBackendEvent<K extends BackendEventName>(
  name: K,
  handler: BackendEventHandler<K>,
): Promise<UnlistenFn> {
  return listen<BackendEventMap[K]>(name, (event) => handler(event.payload));
}

export type BackendEventHandlers = {
  [K in BackendEventName]?: BackendEventHandler<K>;
};

/**
 * Subscribe to any selection of backend events and receive one cleanup function.
 * Designed to be called from a React useEffect callback.
 */
export async function listenBackendEvents(
  handlers: BackendEventHandlers,
): Promise<UnlistenFn> {
  const unlisten: UnlistenFn[] = [];

  try {
    if (handlers["file:saved"]) {
      unlisten.push(
        await onBackendEvent("file:saved", handlers["file:saved"]),
      );
    }
    if (handlers["file:save-failed"]) {
      unlisten.push(
        await onBackendEvent("file:save-failed", handlers["file:save-failed"]),
      );
    }
    if (handlers["project:resync"]) {
      unlisten.push(
        await onBackendEvent("project:resync", handlers["project:resync"]),
      );
    }
    if (handlers["file:external-change"]) {
      unlisten.push(
        await onBackendEvent(
          "file:external-change",
          handlers["file:external-change"],
        ),
      );
    }
    if (handlers["file:conflict"]) {
      unlisten.push(
        await onBackendEvent("file:conflict", handlers["file:conflict"]),
      );
    }
    if (handlers["project:dirty-changed"]) {
      unlisten.push(
        await onBackendEvent(
          "project:dirty-changed",
          handlers["project:dirty-changed"],
        ),
      );
    }
    if (handlers["project:uncommitted-changed"]) {
      unlisten.push(
        await onBackendEvent(
          "project:uncommitted-changed",
          handlers["project:uncommitted-changed"],
        ),
      );
    }
    if (handlers["project:tree-changed"]) {
      unlisten.push(
        await onBackendEvent(
          "project:tree-changed",
          handlers["project:tree-changed"],
        ),
      );
    }
  } catch (error: unknown) {
    for (const stop of unlisten) stop();
    throw error;
  }

  return () => {
    for (const stop of unlisten) stop();
  };
}
