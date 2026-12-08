import { useEffect } from "react";
import { isImage } from "@/lib/paths";
import { invalidateAsset } from "@/lib/markdown";
import { toast } from "sonner";
import { listenBackendEvents } from "@/backend";
import {
  useBookStore,
  useConflictsStore,
  useEditorStore,
  useProjectStore,
  useStructureStore,
  useVersionsStore,
} from "@/state";
import { BOOK_FILE, canvasFilePath } from "@/lib/paths";
import { canvasEntriesForFolder } from "@/hooks/useSelectFolder";
import { useNoticesStore } from "@/state/notices";

/** The ONLY subscriber to backend events. Everything else reacts to store changes. */
export function EventsBridge() {
  useEffect(() => {
    let cancelled = false;
    let stop: (() => void) | null = null;

    listenBackendEvents({
      "file:saved": (event) => { void useEditorStore.getState().onFileSaved(event.path); },
      "file:save-failed": (event) => {
        useEditorStore.getState().onSaveFailed(event.path, event.kind, event.message);
        if (!event.path && event.kind !== "drift_detected") {
          toast.error("A project file could not be saved", { description: event.message });
        }
      },
      "file:external-change": (event) => {
        const editor = useEditorStore.getState();
        const structure = useStructureStore.getState();
        const book = useBookStore.getState();
        editor.onExternalChange(event.path, event.kind);
        if (isImage(event.path)) invalidateAsset(event.path); // a changed image is read again by the preview

        if (event.kind === "Removed" && event.path !== BOOK_FILE && event.path !== canvasFilePath(structure.selectedFolder ?? "")) {
          structure.removePaths(event.path);
          book.removePaths(event.path);
        }

        void useProjectStore.getState().refreshTree().then(async () => {
          const current = useStructureStore.getState();
          const folder = current.selectedFolder;
          const treeStructureChanged = event.kind === "Created" || event.kind === "Removed";
          const insideFolder = (path: string, parent: string) => parent === "" || path.startsWith(`${parent}/`);
          const affectsFolderCanvas = folder !== null
            && (event.path === canvasFilePath(folder) || (treeStructureChanged && insideFolder(event.path, folder)));
          if (folder !== null && !current.canvasDirty && affectsFolderCanvas) {
            const entries = canvasEntriesForFolder(useProjectStore.getState().tree, folder);
            await current.selectFolder(folder, entries);
          }
          const bookSource = useBookStore.getState().sourceFolder;
          const affectsBookSource = bookSource !== null
            && (event.path === canvasFilePath(bookSource)
              || (treeStructureChanged && insideFolder(event.path, bookSource)));
          if (affectsBookSource) await useBookStore.getState().refreshOrder();
        }).catch((error) => useNoticesStore.getState().report(error, "external-change-tree"));

        if (event.path === BOOK_FILE && !book.orderLoading) {
          void book.load();
        }
      },
      "file:conflict": (event) => {
        useConflictsStore.getState().push(event);
        toast.warning("A file changed on disk while you were editing", { description: event.path });
      },
      "project:dirty-changed": (event) => useProjectStore.getState().onDirtyChanged(event.count),
      "project:uncommitted-changed": (event) => {
        useProjectStore.getState().onUncommittedChanged(event.count);
        useVersionsStore.getState().onUncommittedChanged();
      },
      "project:tree-changed": () => useProjectStore.getState().onTreeChanged(),
      "project:resync": () => {
        void (async () => {
          const projectStore = useProjectStore.getState();
          const refreshResults = await Promise.allSettled([
            projectStore.refreshTree(),
            projectStore.refreshDirtySummary(),
            projectStore.refreshGitStatus(),
          ]);
          const refreshFailure = refreshResults.find((result) => result.status === "rejected");
          if (refreshFailure?.status === "rejected") useNoticesStore.getState().report(refreshFailure.reason, "project-resync");

          const project = useProjectStore.getState();
          const editor = useEditorStore.getState();
          const structure = useStructureStore.getState();
          const book = useBookStore.getState();
          const cleanTabs = editor.tabs.filter((tab) => tab.kind === "current" && editor.saveState[tab.id] === "clean");
          const tasks: Promise<unknown>[] = cleanTabs.map((tab) => {
            const exists = project.tree.some((entry) => entry.kind === "File" && entry.path === tab.path);
            if (!exists) { editor.discardPaths(tab.path); return Promise.resolve(); }
            return editor.reloadFromDisk(tab.path);
          });

          if (structure.selectedFolder !== null && !structure.canvasDirty) {
            const folder = structure.selectedFolder;
            const entries = canvasEntriesForFolder(project.tree, folder);
            tasks.push(structure.selectFolder(folder, entries));
          }
          if (!book.orderLoading) tasks.push(book.load());
          const results = await Promise.allSettled(tasks);
          const rejected = results.find((result) => result.status === "rejected");
          if (rejected?.status === "rejected") useNoticesStore.getState().report(rejected.reason, "project-resync");
        })();
      },
    })
      .then((unlisten) => { if (cancelled) unlisten(); else stop = unlisten; })
      .catch(() => { /* not running inside Tauri (e.g. plain browser preview) */ });

    return () => { cancelled = true; stop?.(); };
  }, []);

  return null;
}
