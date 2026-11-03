import { create } from "zustand";
import { devtools } from "zustand/middleware";
import { fileApi, gitApi, projectApi } from "@/backend";
import type { Author, DirEntryDto, GitStatus, ProjectInfo } from "./types";
import { useUiConfigStore } from "./uiConfig";
import { useNoticesStore } from "./notices";
import { runBeforeClose, runClosed } from "./lifecycle";

interface ProjectState {
  info: ProjectInfo | null;
  tree: DirEntryDto[];
  gitStatus: GitStatus | null;
  /** Pending + in-flight writes reported by the backend. */
  dirty: number;
  author: Author | null;
  loading: boolean;
  open: (path: string) => Promise<void>;
  create: (path: string) => Promise<void>;
  clone: (url: string, dest: string) => Promise<void>;
  close: () => Promise<void>;
  refreshTree: () => Promise<void>;
  refreshGitStatus: () => Promise<void>;
  flush: () => Promise<void>;
  setAuthor: (a: Author) => void;
  createFile: (path: string) => Promise<void>;
  createFolder: (path: string) => Promise<void>;
  renamePath: (from: string, to: string) => Promise<void>;
  deletePath: (path: string) => Promise<void>;
  onTreeChanged: () => void;
  onUncommittedChanged: (count: number) => void;
  onDirtyChanged: (count: number) => void;
}

/** `uncommittedCount` is derived from gitStatus, never duplicated. */
export const selectUncommittedCount = (s: Pick<ProjectState, "gitStatus">): number => {
  const g = s.gitStatus;
  return g ? g.modified.length + g.added.length + g.deleted.length + g.untracked.length : 0;
};

export const useProjectStore = create<ProjectState>()(
  devtools(
    (set, get) => {
      const adopt = async (info: ProjectInfo) => {
        set({ info, tree: info.tree, dirty: info.dirty.pending_writes + info.dirty.in_flight });
        useUiConfigStore.getState().setLastProject(info.path);
        await get().refreshGitStatus();
        const { authorName, authorEmail } = useUiConfigStore.getState().settings;
        if (authorName && authorEmail) set({ author: { name: authorName, email: authorEmail } });
        else {
          // Fall back to whoever made the latest commit (git config is not exposed by the bridge).
          const last = await gitApi.log(1, 0).catch(() => []);
          set({ author: last[0]?.author ?? null });
        }
      };
      const guarded = async (fn: () => Promise<void>, ctx: string) => {
        set({ loading: true });
        try { await fn(); } catch (e) { useNoticesStore.getState().report(e, ctx); throw e; } finally { set({ loading: false }); }
      };
      const refreshTreeSafe = () => get().refreshTree().catch((e) => useNoticesStore.getState().report(e, "tree"));

      return {
        info: null, tree: [], gitStatus: null, dirty: 0, author: null, loading: false,
        open: (path) => guarded(async () => adopt(await projectApi.open(path)), "open"),
        create: (path) => guarded(async () => adopt(await projectApi.create(path)), "create"),
        clone: (url, dest) => guarded(async () => { await gitApi.clone(url, dest); adopt(await projectApi.open(dest)); }, "clone"),
        close: async () => {
          await runBeforeClose();
          await projectApi.flush();
          await projectApi.close();
          await runClosed();
          useUiConfigStore.getState().setLastProject(null);
          set({ info: null, tree: [], gitStatus: null, dirty: 0, author: null });
        },
        refreshTree: async () => set({ tree: await fileApi.tree() }),
        refreshGitStatus: async () => set({ gitStatus: await gitApi.status() }),
        flush: () => projectApi.flush(),
        setAuthor: (author) => {
          set({ author });
          useUiConfigStore.getState().updateSettings({ authorName: author.name, authorEmail: author.email });
        },
        createFile: async (path) => { await fileApi.create(path); await refreshTreeSafe(); },
        // The backend has no mkdir command; folders exist implicitly through their files.
        createFolder: async (path) => { await fileApi.create(`${path}/untitled.md`); await refreshTreeSafe(); },
        renamePath: async (from, to) => { await fileApi.rename(from, to); await refreshTreeSafe(); },
        deletePath: async (path) => { await fileApi.delete(path); await refreshTreeSafe(); },
        onTreeChanged: () => { void refreshTreeSafe(); },
        onUncommittedChanged: () => { get().refreshGitStatus().catch((e) => useNoticesStore.getState().report(e, "git-status")); },
        onDirtyChanged: (dirty) => set({ dirty }),
      };
    },
    { name: "project" },
  ),
);
