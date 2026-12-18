import { create } from "zustand";
import { devtools, persist } from "zustand/middleware";
import { gitApi } from "@/backend";
import type { CompareRequest, Comparison, GitRefs, ResolvedRef } from "@/backend/types";
import { REF_EMPTY_TREE, REF_INDEX, REF_WORKING_TREE } from "@/backend/types";
import type { View } from "@/domains/gittree/camera";
import { useProjectStore } from "./project";
import { useUiConfigStore } from "./uiConfig";
import { useEditorStore } from "./editor";
import { useVersionsStore } from "./versions";
import { onProjectClosed } from "./lifecycle";

export type ViewMode = "tree" | "list";
export type RefSide = "base" | "target";
export interface RefCheck { state: "idle" | "checking" | "ok" | "error"; message: string | null; resolved: ResolvedRef | null }
const idle = (): RefCheck => ({ state: "idle", message: null, resolved: null });

export const keyOf = (c: { base: string; target: string; mergeBase: boolean; showIgnored: boolean }) =>
  `${c.base}|${c.target}|${c.mergeBase ? "mb" : "direct"}|${c.showIgnored ? "ign" : "-"}`;

interface GitTreeState {
  // What is compared.
  base: string;
  target: string;
  mergeBase: boolean;
  refs: GitRefs | null;
  checks: Record<RefSide, RefCheck>;
  // What was last computed successfully (kept on screen while a newer request fails).
  data: Comparison | null;
  dataKey: string | null;
  /** The request that produced `data` (diffs opened from this tree use it, not a pending edit). */
  dataRequest: CompareRequest | null;
  loading: boolean;
  error: string | null;
  invalid: RefSide | null;
  stale: boolean;
  initialized: boolean;
  needsRefresh: boolean;
  /** Bumped on every successful comparison; the editor's diff views reload when it changes. */
  generation: number;
  // View state: survives leaving the page (the editor can be open) while the comparison is unchanged.
  expanded: Record<string, boolean>;
  query: string;
  onlyChanged: boolean;
  showIgnored: boolean;
  renameRelations: boolean;
  viewMode: ViewMode;
  selected: string | null;
  focused: string | null;
  notice: string | null;
  view: View | null;
  historyOpen: boolean;
  /** "Viewed" marks per project: path → fingerprint of the content that was viewed. */
  viewed: Record<string, Record<string, string>>;

  loadRefs: () => Promise<void>;
  setComparison: (next: { base?: string; target?: string; mergeBase?: boolean }) => void;
  swap: () => void;
  validate: (side: RefSide, spec: string) => Promise<ResolvedRef | null>;
  refresh: (opts?: { quiet?: boolean }) => Promise<void>;
  ensureFresh: () => void;
  toggle: (path: string, value?: boolean) => void;
  setExpanded: (paths: string[], value: boolean) => void;
  openPath: (paths: string[]) => void;
  select: (path: string | null) => void;
  setFocused: (path: string | null) => void;
  setNotice: (n: string | null) => void;
  setQuery: (q: string) => void;
  setOnlyChanged: (v: boolean) => void;
  setShowIgnored: (v: boolean) => void;
  setRenameRelations: (v: boolean) => void;
  setViewMode: (m: ViewMode) => void;
  setView: (v: View) => void;
  setHistoryOpen: (v: boolean) => void;
  setViewed: (path: string, fingerprint: string | null) => void;
  reset: () => void;
}

const projectKey = () => useProjectStore.getState().info?.path ?? "";
let seq = 0;
let timer: ReturnType<typeof setTimeout> | undefined;

const initialView = () => ({
  base: "HEAD", target: REF_WORKING_TREE, mergeBase: false,
  refs: null as GitRefs | null, checks: { base: idle(), target: idle() },
  data: null as Comparison | null, dataKey: null as string | null, dataRequest: null as CompareRequest | null, loading: false, error: null as string | null,
  invalid: null as RefSide | null, stale: false, initialized: false, needsRefresh: false, generation: 0,
  expanded: {} as Record<string, boolean>, query: "", onlyChanged: false, showIgnored: false, renameRelations: true,
  viewMode: "tree" as ViewMode, selected: null as string | null, focused: null as string | null, notice: null as string | null,
  view: null as View | null, historyOpen: false,
});

const messageOf = (e: unknown) => (e instanceof Error ? e.message : String(e));
const sideOfMessage = (m: string): RefSide | null => (/base reference/i.test(m) ? "base" : /target reference/i.test(m) ? "target" : null);

export const useGitTreeStore = create<GitTreeState>()(
  devtools(
    persist(
      (set, get) => ({
        ...initialView(),
        viewed: {},

        loadRefs: async () => {
          try {
            const refs = await gitApi.refs();
            set({ refs });
            if (!get().initialized) {
              // First visit: a repository without commits cannot start from HEAD.
              set({ initialized: true, ...(refs.head.unborn ? { base: REF_EMPTY_TREE, target: REF_WORKING_TREE } : {}) });
            } else if (refs.head.unborn && get().base === "HEAD") {
              set({ base: REF_EMPTY_TREE });
            }
          } catch (e) {
            set({ error: messageOf(e) });
          }
        },

        setComparison: (next) => {
          set({ ...next, selected: null, notice: null });
          void get().refresh();
        },
        swap: () => {
          const { base, target, mergeBase } = get();
          // A merge base is symmetric but its direction is not: keep the flag, swap the sides.
          set({ base: target, target: base, mergeBase, selected: null, notice: null });
          void get().refresh();
        },

        validate: async (side, spec) => {
          set((s) => ({ checks: { ...s.checks, [side]: { state: "checking", message: null, resolved: s.checks[side].resolved } } }));
          try {
            const resolved = await gitApi.resolveRef(spec);
            set((s) => ({ checks: { ...s.checks, [side]: { state: "ok", message: null, resolved } } }));
            return resolved;
          } catch (e) {
            set((s) => ({ checks: { ...s.checks, [side]: { state: "error", message: messageOf(e), resolved: null } } }));
            return null;
          }
        },

        refresh: async () => {
          const s0 = get();
          if (!useProjectStore.getState().info) return;
          const token = ++seq;
          const key = keyOf(s0);
          const request: CompareRequest = { base: s0.base, target: s0.target, merge_base: s0.mergeBase, include_ignored: s0.showIgnored };
          set({ loading: true, error: null });
          const [base, target] = await Promise.all([get().validate("base", s0.base), get().validate("target", s0.target)]);
          if (token !== seq) return;
          if (!base || !target) {
            const side: RefSide = !base ? "base" : "target";
            const message = (!base ? get().checks.base.message : get().checks.target.message) ?? "Invalid reference";
            set({ loading: false, error: message, invalid: side, stale: get().data !== null });
            return;
          }
          try {
            const data = await gitApi.compare(request);
            if (token !== seq) return;
            set((s) => ({ data, dataKey: key, dataRequest: request, loading: false, error: null, invalid: null, stale: false, needsRefresh: false, generation: s.generation + 1 }));
          } catch (e) {
            if (token !== seq) return;
            const message = messageOf(e);
            set({ loading: false, error: message, invalid: sideOfMessage(message), stale: get().data !== null });
          }
        },

        ensureFresh: () => {
          const s = get();
          if (s.dataKey === null || s.needsRefresh || s.dataKey !== keyOf(s)) void s.refresh();
        },

        toggle: (path, value) => set((s) => ({ expanded: { ...s.expanded, [path]: value ?? !(s.expanded[path] ?? true) } })),
        setExpanded: (paths, value) => set((s) => {
          const expanded = { ...s.expanded };
          for (const p of paths) expanded[p] = value;
          return { expanded };
        }),
        openPath: (paths) => set((s) => {
          const expanded = { ...s.expanded };
          for (const p of paths) expanded[p] = true;
          return { expanded };
        }),
        select: (path) => set({ selected: path, focused: path ?? get().focused, notice: null }),
        setFocused: (focused) => set({ focused }),
        setNotice: (notice) => set({ notice }),
        setQuery: (query) => set({ query }),
        setOnlyChanged: (onlyChanged) => set({ onlyChanged }),
        setShowIgnored: (showIgnored) => {
          set({ showIgnored });
          void get().refresh();
        },
        setRenameRelations: (renameRelations) => set({ renameRelations }),
        setViewMode: (viewMode) => set({ viewMode }),
        setView: (view) => set({ view }),
        setHistoryOpen: (historyOpen) => set({ historyOpen }),
        setViewed: (path, fingerprint) => set((s) => {
          const key = projectKey();
          const mine = { ...(s.viewed[key] ?? {}) };
          if (fingerprint === null) delete mine[path]; else mine[path] = fingerprint;
          return { viewed: { ...s.viewed, [key]: mine } };
        }),
        reset: () => { seq += 1; set({ ...initialView() }); },
      }),
      { name: "mosaicplus.gitTree", version: 1, partialize: (s) => ({ viewed: s.viewed }) },
    ),
    { name: "gitTree" },
  ),
);

/** A path's "viewed" mark is valid only while the content on both sides is the one that was viewed. */
export const isViewed = (viewed: Record<string, Record<string, string>>, path: string, fingerprint: string) =>
  viewed[projectKey()]?.[path] === fingerprint;

// ---- keeping the tree fresh -----------------------------------------------------------------

const pageIsActive = () =>
  useUiConfigStore.getState().domain === "versions" || useEditorStore.getState().tabs.some((t) => t.kind === "diff");

function schedule() {
  const s = useGitTreeStore.getState();
  if (s.dataKey === null) return;
  useGitTreeStore.setState({ needsRefresh: true });
  if (!pageIsActive()) return;
  clearTimeout(timer);
  timer = setTimeout(() => void useGitTreeStore.getState().refresh(), 400);
}

// The backend emits a git-status event after every change on disk; the comparison follows it.
useProjectStore.subscribe((s, prev) => {
  if (s.info?.path !== prev.info?.path) { useGitTreeStore.getState().reset(); return; }
  if (s.gitStatus !== prev.gitStatus) schedule();
});
useVersionsStore.subscribe((s, prev) => {
  if (s.log[0]?.id !== prev.log[0]?.id) {
    void useGitTreeStore.getState().loadRefs();
    schedule();
  }
});
onProjectClosed(() => useGitTreeStore.getState().reset());

export { REF_EMPTY_TREE, REF_INDEX, REF_WORKING_TREE };
