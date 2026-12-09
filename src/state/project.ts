import { create } from "zustand";
import { clearAssets } from "@/lib/markdown";
import { devtools } from "zustand/middleware";
import { fileApi, gitApi, projectApi } from "@/backend";
import type { Author, DirEntryDto, GitStatus, ProjectInfo, RecentProject } from "./types";
import { useUiConfigStore } from "./uiConfig";
import { registerNoProjectSink, useNoticesStore } from "./notices";
import { runBeforeClose, runClosed } from "./lifecycle";

interface ProjectState {
  info: ProjectInfo | null;
  tree: DirEntryDto[];
  gitStatus: GitStatus | null;
  /** Pending + in-flight writes reported by the backend. */
  dirty: number;
  author: Author | null;
  recents: RecentProject[];
  loading: boolean;
  open: (path: string) => Promise<void>;
  create: (path: string) => Promise<void>;
  clone: (url: string, dest: string) => Promise<void>;
  close: (force?: boolean) => Promise<void>;
  refreshTree: () => Promise<void>;
  refreshGitStatus: () => Promise<void>;
  refreshDirtySummary: () => Promise<void>;
  refreshRecentProjects: () => Promise<void>;
  removeRecentProject: (path: string) => Promise<void>;
  flush: () => Promise<void>;
  setAuthor: (a: Author) => void;
  updateAuthorIdentity: (name: string, email: string) => void;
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
      const refreshTreeSafe = () => get().refreshTree().catch((e) => useNoticesStore.getState().report(e, "tree"));
      const refreshRecentsSafe = () => get().refreshRecentProjects().catch(() => undefined);

      const adopt = async (info: ProjectInfo) => {
        clearAssets(); // cached image bytes belong to the previous project
        if (get().info) await runClosed();
        useNoticesStore.getState().dismiss();
        set({ info, tree: info.tree, dirty: info.dirty.pending_writes + info.dirty.in_flight });
        useUiConfigStore.getState().setLastProject(info.path);
        await Promise.allSettled([get().refreshGitStatus(), refreshRecentsSafe()]);

        const { authorName, authorEmail } = useUiConfigStore.getState().settings;
        if (authorName && authorEmail) set({ author: { name: authorName, email: authorEmail } });
        else {
          // Fall back to the latest commit author; the backend does not expose git config.
          const last = await gitApi.log(1, 0).catch(() => []);
          set({ author: last[0]?.author ?? null });
        }
      };

      const guarded = async (fn: () => Promise<void>, context: string) => {
        set({ loading: true });
        try { await fn(); }
        catch (error) { useNoticesStore.getState().report(error, context); throw error; }
        finally { set({ loading: false }); }
      };

      const resetAfterBackendClose = async () => {
        await runClosed();
        useNoticesStore.getState().dismiss();
        useUiConfigStore.getState().setLastProject(null);
        set({ info: null, tree: [], gitStatus: null, dirty: 0, author: null });
        await refreshRecentsSafe();
      };

      return {
        info: null, tree: [], gitStatus: null, dirty: 0, author: null, recents: [], loading: false,

        open: (path) => guarded(async () => {
          if (get().info) await runBeforeClose();
          await adopt(await projectApi.open(path));
        }, "open"),
        create: (path) => guarded(async () => {
          if (get().info) await runBeforeClose();
          await adopt(await projectApi.create(path));
        }, "create"),
        clone: (url, dest) => guarded(async () => {
          await gitApi.clone(url, dest);
          if (get().info) await runBeforeClose();
          await adopt(await projectApi.open(dest));
        }, "clone"),

        close: async (force = false) => {
          // The backend performs the authoritative flush. Frontend flush hooks first enqueue
          // any editor/canvas/book changes; a failed close leaves this project mounted.
          if (!force) await runBeforeClose();
          await projectApi.close(force);
          clearAssets();
          await resetAfterBackendClose();
        },

        refreshTree: async () => set({ tree: await fileApi.tree() }),
        refreshGitStatus: async () => set({ gitStatus: await gitApi.status() }),
        refreshDirtySummary: async () => {
          const summary = await projectApi.dirtySummary();
          set({ dirty: summary.pending_writes + summary.in_flight });
        },
        refreshRecentProjects: async () => set({ recents: await projectApi.recentList() }),
        removeRecentProject: async (path) => {
          await projectApi.recentRemove(path);
          await get().refreshRecentProjects();
        },
        flush: () => projectApi.flush(),

        setAuthor: (author) => {
          set({ author });
          useUiConfigStore.getState().updateSettings({ authorName: author.name, authorEmail: author.email });
        },
        updateAuthorIdentity: (authorName, authorEmail) => {
          useUiConfigStore.getState().updateSettings({ authorName, authorEmail });
          set({ author: authorName.trim() && authorEmail.trim() ? { name: authorName, email: authorEmail } : null });
        },

        createFile: async (path) => { await fileApi.create(path); await refreshTreeSafe(); },
        createFolder: async (path) => { await fileApi.createDir(path); await refreshTreeSafe(); },
        renamePath: async (from, to) => { await fileApi.rename(from, to); await refreshTreeSafe(); },
        deletePath: async (path) => { await fileApi.delete(path); await refreshTreeSafe(); },

        onTreeChanged: () => { void refreshTreeSafe(); },
        onUncommittedChanged: () => {
          get().refreshGitStatus().catch((e) => useNoticesStore.getState().report(e, "git-status"));
        },
        onDirtyChanged: (dirty) => set({ dirty }),
      };
    },
    { name: "project" },
  ),
);

registerNoProjectSink(() => {
  void runClosed();
  useNoticesStore.getState().dismiss();
  useUiConfigStore.getState().setLastProject(null);
  useProjectStore.setState({ info: null, tree: [], gitStatus: null, dirty: 0, author: null });
});
