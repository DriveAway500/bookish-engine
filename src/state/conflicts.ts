import { create } from "zustand";
import { devtools } from "zustand/middleware";
import { fileApi } from "@/backend";
import type { ConflictKind, FileConflictEvent } from "./types";
import { useEditorStore, tabIdOf } from "./editor";
import { useNoticesStore, registerConflictSink } from "./notices";
import { onProjectClosed } from "./lifecycle";

export interface FileConflict { path: string; kind: ConflictKind; at: number }

interface ConflictsState {
  conflicts: FileConflict[];
  activePath: string | null;
  push: (event: Pick<FileConflictEvent, "path" | "kind">) => void;
  setActive: (path: string | null) => void;
  resolveKeepMine: (path: string) => Promise<void>;
  resolveKeepDisk: (path: string) => Promise<void>;
  dismiss: (path: string) => void;
}

export const useConflictsStore = create<ConflictsState>()(
  devtools(
    (set, get) => ({
      conflicts: [],
      activePath: null,
      push: (event) => set((state) => ({
        conflicts: [...state.conflicts.filter((conflict) => conflict.path !== event.path), {
          path: event.path, kind: event.kind, at: Date.now(),
        }],
        activePath: state.activePath ?? event.path,
      })),
      setActive: (activePath) => set({ activePath }),
      dismiss: (path) => set((state) => {
        const conflicts = state.conflicts.filter((conflict) => conflict.path !== path);
        return { conflicts, activePath: state.activePath === path ? conflicts[0]?.path ?? null : state.activePath };
      }),

      resolveKeepMine: async (path) => {
        try {
          const editor = useEditorStore.getState();
          const tabId = tabIdOf("current", path);
          if (editor.buffers[tabId] !== undefined) await editor.flush(tabId);
          // file_write cannot resolve a conflict: this command atomically selects the buffer
          // held by the backend and schedules it for persistence.
          await fileApi.resolveConflict(path, "keep_mine");
          get().dismiss(path);
        } catch (error) {
          useNoticesStore.getState().report(error, "conflict");
          throw error;
        }
      },

      resolveKeepDisk: async (path) => {
        try {
          const conflict = get().conflicts.find((entry) => entry.path === path);
          await fileApi.resolveConflict(path, "take_theirs");
          if (conflict?.kind === "DeletedExternally") {
            useEditorStore.getState().discardPaths(path);
          } else {
            await useEditorStore.getState().reloadFromDisk(path);
          }
          get().dismiss(path);
        } catch (error) {
          useNoticesStore.getState().report(error, "conflict");
          throw error;
        }
      },
    }),
    { name: "conflicts" },
  ),
);

registerConflictSink((path) => useConflictsStore.getState().push({ path, kind: "DirtyVsExternal" }));
onProjectClosed(() => useConflictsStore.setState({ conflicts: [], activePath: null }));
