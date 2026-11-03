import { useEffect } from "react";
import { toast } from "sonner";
import { listenBackendEvents } from "@/backend";
import { useConflictsStore, useEditorStore, useProjectStore, useVersionsStore } from "@/state";

/**
 * The ONLY subscriber to backend events. Everything else reacts to store changes.
 * Renders nothing.
 */
export function EventsBridge() {
  useEffect(() => {
    let cancelled = false;
    let stop: (() => void) | null = null;

    listenBackendEvents({
      "file:saved": (e) => useEditorStore.getState().onFileSaved(e.path),
      "file:external-change": (e) => {
        useEditorStore.getState().onExternalChange(e.path, e.kind);
        void useProjectStore.getState().refreshTree();
      },
      "file:conflict": (e) => {
        useConflictsStore.getState().push(e);
        toast.warning("A file changed on disk while you were editing", { description: e.path });
      },
      "project:dirty-changed": (e) => useProjectStore.getState().onDirtyChanged(e.count),
      "project:uncommitted-changed": (e) => {
        useProjectStore.getState().onUncommittedChanged(e.count);
        useVersionsStore.getState().onUncommittedChanged(); // keeps the commit tree fresh without manual refresh
      },
      "project:tree-changed": () => useProjectStore.getState().onTreeChanged(),
    })
      .then((un) => { if (cancelled) un(); else stop = un; })
      .catch(() => { /* not running inside Tauri (e.g. plain browser preview) */ });

    return () => { cancelled = true; stop?.(); };
  }, []);
  return null;
}
