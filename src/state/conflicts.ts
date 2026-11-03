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
  /** Overwrite the disk version with the editor buffer. */
  resolveKeepMine: (path: string) => Promise<void>;
  /** Discard the buffer and follow the disk (or accept the external deletion). */
  resolveKeepDisk: (path: string) => Promise<void>;
  dismiss: (path: string) => void;
}

export const useConflictsStore = create<ConflictsState>()(
  devtools(
    (set, get) => ({
      conflicts: [],
      activePath: null,
      push: (e) =>
        set((s) => ({
          conflicts: [...s.conflicts.filter((c) => c.path !== e.path), { path: e.path, kind: e.kind, at: Date.now() }],
          activePath: s.activePath ?? e.path,
        })),
      setActive: (activePath) => set({ activePath }),
      dismiss: (path) =>
        set((s) => {
          const conflicts = s.conflicts.filter((c) => c.path !== path);
          return { conflicts, activePath: s.activePath === path ? conflicts[0]?.path ?? null : s.activePath };
        }),
      resolveKeepMine: async (path) => {
        try {
          const ed = useEditorStore.getState();
          const content = ed.buffers[tabIdOf("current", path)];
          if (content !== undefined) await fileApi.write(path, content);
          get().dismiss(path);
        } catch (e) { useNoticesStore.getState().report(e, "conflict"); }
      },
      resolveKeepDisk: async (path) => {
        try {
          const c = get().conflicts.find((x) => x.path === path);
          if (c?.kind === "DeletedExternally") await useEditorStore.getState().closeByPath(path);
          else await useEditorStore.getState().reloadFromDisk(path);
          get().dismiss(path);
        } catch (e) { useNoticesStore.getState().report(e, "conflict"); }
      },
    }),
    { name: "conflicts" },
  ),
);

registerConflictSink((path) => useConflictsStore.getState().push({ path, kind: "DirtyVsExternal" }));
onProjectClosed(() => useConflictsStore.setState({ conflicts: [], activePath: null }));
