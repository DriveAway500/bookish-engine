import { create } from "zustand";
import { devtools } from "zustand/middleware";
import { toast } from "sonner";
import { gitApi } from "@/backend";
import type { Author, CommitInfo, DiffResult, PullReport } from "./types";
import { useNoticesStore } from "./notices";
import { onProjectClosed } from "./lifecycle";
import { parseUnifiedDiff } from "@/lib/diff";

export interface CommitStats { files: number; added: number; removed: number }
export type DiffMode = "commit" | "current";
export interface Filters { query: string; path: string | null }

const PAGE = 50;
let diffToken = 0;
let headTimer: ReturnType<typeof setTimeout> | undefined;

const statsOf = (d: DiffResult): CommitStats => {
  let added = 0, removed = 0;
  for (const f of d.files) { const p = parseUnifiedDiff(f.textual); added += p.wordsAdded; removed += p.wordsRemoved; }
  return { files: d.files.length, added, removed };
};

interface VersionsState {
  log: CommitInfo[];
  hasMore: boolean;
  page: number;
  selectedId: string | null;
  compareId: string | null;
  diff: DiffResult | null;
  /** True when the selected commit has no parent to diff against. */
  isRoot: boolean;
  diffMode: DiffMode;
  stats: Record<string, CommitStats>;
  filters: Filters;
  fileTouchIds: string[];
  /** Create-version modal visibility (opened from the ghost node and the action bar). */
  createOpen: boolean;
  setCreateOpen: (v: boolean) => void;
  loadingLog: boolean;
  loadingMore: boolean;
  loadingDiff: boolean;
  busy: { push: boolean; pull: boolean; commit: boolean };
  loadLog: (opts?: { reset?: boolean }) => Promise<void>;
  loadMore: () => Promise<void>;
  selectCommit: (id: string | null) => Promise<void>;
  setCompare: (id: string | null) => Promise<void>;
  setDiffMode: (m: DiffMode) => Promise<void>;
  setFilters: (patch: Partial<Filters>) => Promise<void>;
  loadFileHistory: (path: string | null) => Promise<void>;
  createCommit: (message: string, author: Author) => Promise<CommitInfo | null>;
  push: () => Promise<void>;
  pull: () => Promise<PullReport | null>;
  openParallel: (id: string) => Promise<string | null>;
  restore: (id: string) => Promise<boolean>;
  onUncommittedChanged: () => void;
}

export const useVersionsStore = create<VersionsState>()(
  devtools(
    (set, get) => {
      const fail = (e: unknown, ctx: string) => useNoticesStore.getState().report(e, ctx);

      const prefetchStats = async (ids: string[]) => {
        const all = get().log;
        const queue = ids.filter((id) => !get().stats[id]);
        const worker = async () => {
          for (let id = queue.shift(); id; id = queue.shift()) {
            const commit = all.find((c) => c.id === id);
            const parent = commit?.parents[0];
            if (!parent) continue;
            try { const d = await gitApi.diff(parent, id); set((s) => ({ stats: { ...s.stats, [id]: statsOf(d) } })); } catch { /* summary is optional */ }
          }
        };
        await Promise.all([worker(), worker()]);
      };

      const loadDiff = async () => {
        const { selectedId, compareId, log, diffMode } = get();
        const token = ++diffToken;
        if (!selectedId) { set({ diff: null, isRoot: false, loadingDiff: false }); return; }
        const selected = log.find((c) => c.id === selectedId);
        const idx = log.findIndex((c) => c.id === selectedId);
        let from: string | undefined, to: string | undefined;
        if (compareId) {
          const ci = log.findIndex((c) => c.id === compareId);
          [from, to] = ci > idx ? [compareId, selectedId] : [selectedId, compareId]; // older -> newer
        } else if (diffMode === "current") { from = selectedId; to = log[0]?.id; }
        else { from = selected?.parents[0]; to = selectedId; }
        if (!from || !to || from === to) { set({ diff: null, isRoot: !compareId && diffMode === "commit" && (selected?.parents.length ?? 0) === 0, loadingDiff: false }); return; }
        set({ loadingDiff: true, isRoot: false });
        try {
          const diff = await gitApi.diff(from, to);
          if (token !== diffToken) return;
          set((s) => ({ diff, loadingDiff: false, stats: !compareId && diffMode === "commit" ? { ...s.stats, [selectedId]: statsOf(diff) } : s.stats }));
        } catch (e) { if (token === diffToken) { set({ diff: null, loadingDiff: false }); fail(e, "diff"); } }
      };

      return {
        log: [], hasMore: false, page: 0, selectedId: null, compareId: null, diff: null, isRoot: false, diffMode: "commit",
        stats: {}, filters: { query: "", path: null }, fileTouchIds: [],
        createOpen: false,
        setCreateOpen: (createOpen) => set({ createOpen }),
        loadingLog: false, loadingMore: false, loadingDiff: false, busy: { push: false, pull: false, commit: false },

        loadLog: async ({ reset = true } = {}) => {
          if (reset) set({ loadingLog: true });
          try {
            const path = get().filters.path;
            const items = path ? await gitApi.fileHistory(path) : await gitApi.log(PAGE, reset ? 0 : get().log.length);
            set((s) => ({ log: reset ? items : [...s.log, ...items], hasMore: !path && items.length === PAGE, page: reset ? 1 : s.page + 1, loadingLog: false }));
            const { selectedId, log } = get();
            if (!selectedId || !log.some((c) => c.id === selectedId)) await get().selectCommit(log[0]?.id ?? null);
            void prefetchStats(get().log.slice(0, 12).map((c) => c.id));
          } catch (e) { set({ loadingLog: false }); fail(e, "log"); }
        },
        loadMore: async () => {
          const s = get();
          if (!s.hasMore || s.loadingMore || s.loadingLog) return;
          set({ loadingMore: true });
          try { await get().loadLog({ reset: false }); } finally { set({ loadingMore: false }); }
        },

        selectCommit: async (id) => { set({ selectedId: id, compareId: null }); await loadDiff(); },
        setCompare: async (id) => { set({ compareId: id }); await loadDiff(); },
        setDiffMode: async (diffMode) => { set({ diffMode }); await loadDiff(); },
        setFilters: async (patch) => {
          const pathChanged = patch.path !== undefined && patch.path !== get().filters.path;
          set((s) => ({ filters: { ...s.filters, ...patch } }));
          if (pathChanged) await get().loadLog({ reset: true });
        },
        loadFileHistory: async (path) => {
          if (!path) { set({ fileTouchIds: [] }); return; }
          try { const h = await gitApi.fileHistory(path); set({ fileTouchIds: h.map((c) => c.id) }); } catch { set({ fileTouchIds: [] }); }
        },

        createCommit: async (message, author) => {
          set((s) => ({ busy: { ...s.busy, commit: true } }));
          try {
            const previousHead = get().log[0]?.id;
            const info = await gitApi.commit(message, author);
            if (info.id === previousHead) toast.info("Nothing changed", { description: "The current version already contains all saved changes." });
            else toast.success("Version created");
            await get().loadLog({ reset: true });
            await get().selectCommit(info.id);
            return info;
          } catch (e) { fail(e, "commit"); return null; }
          finally { set((s) => ({ busy: { ...s.busy, commit: false } })); }
        },

        push: async () => {
          set((s) => ({ busy: { ...s.busy, push: true } }));
          try {
            const r = await gitApi.push();
            toast.success(r.updated ? `Sent ${r.commits_pushed} version${r.commits_pushed === 1 ? "" : "s"}` : "Nothing to send");
          } catch (e) { fail(e, "push"); }
          finally { set((s) => ({ busy: { ...s.busy, push: false } })); }
        },
        pull: async () => {
          set((s) => ({ busy: { ...s.busy, pull: true } }));
          try {
            const r = await gitApi.pull();
            if (r.conflicts.length) {
              toast.warning("The remote merge was aborted", {
                description: `Resolve these files manually outside MosaicPlus: ${r.conflicts.join(", ")}`,
                duration: 10000,
              });
            } else toast.success(r.updated ? `Received ${r.commits_pulled} version${r.commits_pulled === 1 ? "" : "s"}` : "Already up to date");
            if (r.updated) await get().loadLog({ reset: true });
            return r;
          } catch (e) { fail(e, "pull"); return null; }
          finally { set((s) => ({ busy: { ...s.busy, pull: false } })); }
        },

        openParallel: async (id) => {
          try { return await gitApi.checkoutParallel(id); } catch (e) { fail(e, "parallel"); return null; }
        },
        restore: async (id) => {
          try { await gitApi.restore(id); toast.success("Working folder restored"); return true; }
          catch (e) { fail(e, "restore"); return false; }
        },

        /** project:uncommitted-changed → cheap HEAD probe, full reload only when HEAD moved. */
        onUncommittedChanged: () => {
          clearTimeout(headTimer);
          headTimer = setTimeout(async () => {
            try {
              const [head] = await gitApi.log(1, 0);
              if (head && head.id !== get().log[0]?.id && !get().filters.path) await get().loadLog({ reset: true });
            } catch { /* transient */ }
          }, 300);
        },
      };
    },
    { name: "versions" },
  ),
);

export const selectVisibleLog = (s: Pick<VersionsState, "log" | "filters">): CommitInfo[] => {
  const q = s.filters.query.trim().toLowerCase();
  if (!q) return s.log;
  return s.log.filter((c) => c.message.toLowerCase().includes(q) || c.short_id.startsWith(q) || c.author.name.toLowerCase().includes(q));
};

onProjectClosed(() => {
  clearTimeout(headTimer);
  useVersionsStore.setState({ log: [], hasMore: false, selectedId: null, compareId: null, diff: null, stats: {}, fileTouchIds: [], filters: { query: "", path: null } });
});
