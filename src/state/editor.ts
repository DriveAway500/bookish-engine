import { create } from "zustand";
import { devtools } from "zustand/middleware";
import { fileApi } from "@/backend";
import type { CompareRequest } from "@/backend/types";
import type { ExternalKind, SaveFailureKind } from "./types";
import { useUiConfigStore } from "./uiConfig";
import { useNoticesStore } from "./notices";
import { useStructureStore } from "./structure";
import { useBookStore } from "./book";
import { onBeforeProjectClose, onProjectClosed } from "./lifecycle";
import { basename, isImage, pathMatches } from "@/lib/paths";
import { arrayMove } from "@/lib/utils";
import { toast } from "sonner";

export type SaveState = "clean" | "pending" | "saving" | "error";
export interface Tab {
  id: string;
  path: string;
  /** `diff` and `commit` tabs show Git data: they have no file buffer and are never saved. */
  kind: "current" | "parallel" | "diff" | "commit";
  label: string;
  readOnly: boolean;
  pinned?: boolean;
  /** Short commit hash for parallel tabs. */
  hash?: string;
  /** For parallel tabs: the path of the same file in the present project. */
  currentPath?: string;
  /** What a `diff` or `commit` tab shows. */
  git?: GitTabPayload;
}
export interface GitTabPayload {
  /** Repository path of the compared file (diff tabs). */
  path?: string;
  /** The comparison the diff belongs to (diff tabs). */
  request?: CompareRequest;
  /** The commit (commit tabs). */
  commitId?: string;
}
export interface OpenOptions {
  kind?: Tab["kind"];
  label?: string;
  readOnly?: boolean;
  hash?: string;
  currentPath?: string;
  /** Historical content fetched by `git_file_at`; avoids a project-relative file read. */
  content?: string;
}

const AUTOSAVE_MS = 300;
export const tabIdOf = (kind: Tab["kind"], path: string) => `${kind}:${path}`;
const timers = new Map<string, ReturnType<typeof setTimeout>>();
/** Last content handed to the backend per path; confirmed by file:saved or a clean snapshot. */
const inFlight = new Map<string, string>();
/** Counts tab choices, so a file that finishes loading late cannot steal the active tab. */
let latestChoice = 0;

interface EditorState {
  tabs: Tab[];
  activeTabId: string | null;
  buffers: Record<string, string>;
  savedContent: Record<string, string>;
  saveState: Record<string, SaveState>;
  open: (path: string, opts?: OpenOptions) => Promise<string>;
  /** Opens (or refocuses) the diff of one file of a comparison. */
  openGitDiff: (opts: { path: string; request: CompareRequest; label?: string }) => string;
  /** Opens (or refocuses) the details of a commit. */
  openGitCommit: (commitId: string, label: string) => string;
  close: (tabId: string) => Promise<void>;
  closeOthers: (tabId: string) => Promise<void>;
  closeAll: () => Promise<void>;
  closeByPath: (path: string) => Promise<void>;
  closePaths: (path: string) => Promise<void>;
  discardPaths: (path: string) => void;
  activate: (tabId: string) => void;
  togglePin: (tabId: string) => void;
  reorder: (fromId: string, toId: string) => void;
  setBuffer: (tabId: string, content: string) => void;
  flush: (tabId: string) => Promise<void>;
  flushAll: () => Promise<void>;
  reloadFromDisk: (path: string) => Promise<void>;
  returnToPresent: (tabId: string) => Promise<void>;
  renamePaths: (from: string, to: string) => void;
  onFileSaved: (path: string) => Promise<void>;
  onSaveFailed: (path: string | null, kind: SaveFailureKind, message?: string) => void;
  onExternalChange: (path: string, kind: ExternalKind) => void;
}

const patchPreviews = (path: string, content: string) => {
  useStructureStore.getState().patchExcerpt(path, content);
  useBookStore.getState().patchDoc(path, content);
};

export const useEditorStore = create<EditorState>()(
  devtools(
    (set, get) => {
      const scheduleFlush = (tabId: string) => {
        clearTimeout(timers.get(tabId));
        timers.set(tabId, setTimeout(() => { void get().flush(tabId); }, AUTOSAVE_MS));
      };

      return {
        tabs: [], activeTabId: null, buffers: {}, savedContent: {}, saveState: {},

        open: async (path, opts = {}) => {
          const kind = opts.kind ?? "current";
          const id = tabIdOf(kind, path);
          const choice = ++latestChoice;
          if (!get().tabs.some((tab) => tab.id === id)) {
            // Images are binary: the viewer loads them as assets, so there is no text to read or save.
            const image = isImage(path);
            let content = opts.content ?? (image ? "" : undefined);
            let backendReadOnly = false;
            try {
              if (content === undefined) {
                const snapshot = await fileApi.snapshot(path);
                content = snapshot.content;
                backendReadOnly = snapshot.read_only;
                if (snapshot.conflicted) {
                  useNoticesStore.getState().report(new Error(`Resolve the conflict for ${path} before continuing.`), "open-file");
                }
              }
            } catch (error) {
              useNoticesStore.getState().report(error, "open-file");
              throw error;
            }

            const readOnly = Boolean(opts.readOnly || kind === "parallel" || backendReadOnly || image);
            if (backendReadOnly && kind === "current") {
              toast.warning("This file is read-only", { description: "It is binary, too large, or not valid UTF-8." });
            }
            const text = content ?? "";
            const tab: Tab = {
              id,
              path,
              kind,
              label: opts.label ?? basename(path),
              readOnly,
              hash: opts.hash,
              currentPath: opts.currentPath,
            };
            set((s) => s.tabs.some((entry) => entry.id === id) ? s : ({
              tabs: [...s.tabs, tab],
              buffers: { ...s.buffers, [id]: text },
              savedContent: { ...s.savedContent, [id]: text },
              saveState: { ...s.saveState, [id]: "clean" },
            }));
          }
          if (choice === latestChoice || get().activeTabId === null) set({ activeTabId: id });
          useUiConfigStore.getState().setEditorVisible(true);
          return id;
        },

        openGitDiff: ({ path, request, label }) => {
          const id = tabIdOf("diff", path);
          const git: GitTabPayload = { path, request };
          const text = label ?? `${basename(path)} · diff`;
          latestChoice += 1;
          set((s) => ({
            tabs: s.tabs.some((tab) => tab.id === id)
              // Already open: refocus it and point it at the comparison that is current now.
              ? s.tabs.map((tab) => tab.id === id ? { ...tab, label: text, git } : tab)
              : [...s.tabs, { id, path: `@git/diff/${path}`, kind: "diff", label: text, readOnly: true, git }],
            buffers: { ...s.buffers, [id]: "" },
            savedContent: { ...s.savedContent, [id]: "" },
            saveState: { ...s.saveState, [id]: "clean" },
            activeTabId: id,
          }));
          useUiConfigStore.getState().setEditorVisible(true);
          return id;
        },

        openGitCommit: (commitId, label) => {
          const id = tabIdOf("commit", commitId);
          latestChoice += 1;
          set((s) => ({
            tabs: s.tabs.some((tab) => tab.id === id)
              ? s.tabs
              : [...s.tabs, { id, path: `@git/commit/${commitId}`, kind: "commit", label, readOnly: true, git: { commitId } }],
            buffers: { ...s.buffers, [id]: "" },
            savedContent: { ...s.savedContent, [id]: "" },
            saveState: { ...s.saveState, [id]: "clean" },
            activeTabId: id,
          }));
          useUiConfigStore.getState().setEditorVisible(true);
          return id;
        },

        close: async (tabId) => {
          await get().flush(tabId);
          const { tabs, activeTabId } = get();
          const idx = tabs.findIndex((tab) => tab.id === tabId);
          if (idx < 0) return;
          const next = tabs.filter((tab) => tab.id !== tabId);
          const rest = (record: Record<string, unknown>) => Object.fromEntries(Object.entries(record).filter(([key]) => key !== tabId));
          const nextActive = activeTabId !== tabId && next.some((tab) => tab.id === activeTabId)
            ? activeTabId
            : (next[idx] ?? next[idx - 1] ?? next[0] ?? null)?.id ?? null;
          clearTimeout(timers.get(tabId));
          timers.delete(tabId);
          set((s) => ({
            tabs: next,
            activeTabId: nextActive,
            buffers: rest(s.buffers) as Record<string, string>,
            savedContent: rest(s.savedContent) as Record<string, string>,
            saveState: rest(s.saveState) as Record<string, SaveState>,
          }));
          if (next.length === 0) useUiConfigStore.getState().setEditorVisible(false);
        },

        closeOthers: async (tabId) => {
          if (!get().tabs.some((tab) => tab.id === tabId)) return;
          for (const tab of [...get().tabs]) {
            if (tab.id !== tabId && !tab.pinned) await get().close(tab.id);
          }
          get().activate(tabId);
        },
        closeAll: async () => { for (const tab of [...get().tabs]) if (!tab.pinned) await get().close(tab.id); },
        closeByPath: async (path) => { for (const tab of get().tabs.filter((entry) => entry.path === path)) await get().close(tab.id); },
        closePaths: async (path) => {
          for (const tab of get().tabs.filter((entry) =>
            (entry.kind === "current" && pathMatches(entry.path, path)) ||
            (entry.kind === "parallel" && entry.currentPath !== undefined && pathMatches(entry.currentPath, path)))) {
            await get().close(tab.id);
          }
        },
        discardPaths: (path) => {
          const removed = get().tabs.filter((entry) =>
            (entry.kind === "current" && pathMatches(entry.path, path)) ||
            (entry.kind === "parallel" && entry.currentPath !== undefined && pathMatches(entry.currentPath, path)));
          if (!removed.length) return;
          const ids = new Set(removed.map((tab) => tab.id));
          for (const tab of removed) {
            clearTimeout(timers.get(tab.id));
            timers.delete(tab.id);
            if (tab.kind === "current") inFlight.delete(tab.path);
          }
          set((state) => {
            const tabs = state.tabs.filter((tab) => !ids.has(tab.id));
            const rest = <T,>(record: Record<string, T>) => Object.fromEntries(Object.entries(record).filter(([id]) => !ids.has(id)));
            const activeTabId = state.activeTabId && tabs.some((tab) => tab.id === state.activeTabId)
              ? state.activeTabId
              : tabs[0]?.id ?? null;
            return {
              tabs,
              activeTabId,
              buffers: rest(state.buffers),
              savedContent: rest(state.savedContent),
              saveState: rest(state.saveState),
            };
          });
          if (get().tabs.length === 0) useUiConfigStore.getState().setEditorVisible(false);
        },

        activate: (tabId) => {
          if (!get().tabs.some((tab) => tab.id === tabId)) return;
          latestChoice += 1;
          set({ activeTabId: tabId });
          useUiConfigStore.getState().setEditorVisible(true);
        },
        togglePin: (tabId) => set((s) => ({ tabs: s.tabs.map((tab) => (tab.id === tabId ? { ...tab, pinned: !tab.pinned } : tab)) })),
        reorder: (fromId, toId) => set((s) => {
          const from = s.tabs.findIndex((tab) => tab.id === fromId);
          const to = s.tabs.findIndex((tab) => tab.id === toId);
          if (from < 0 || to < 0 || from === to) return s;
          return { tabs: arrayMove(s.tabs, from, to) };
        }),

        setBuffer: (tabId, content) => {
          const tab = get().tabs.find((entry) => entry.id === tabId);
          if (!tab || tab.readOnly) return;
          clearTimeout(timers.get(tabId));
          const same = content === get().savedContent[tabId];
          set((s) => ({
            buffers: { ...s.buffers, [tabId]: content },
            saveState: { ...s.saveState, [tabId]: same ? "clean" : "pending" },
          }));
          patchPreviews(tab.path, content);
          if (!same) scheduleFlush(tabId);
        },

        flush: async (tabId) => {
          clearTimeout(timers.get(tabId));
          timers.delete(tabId);
          const tab = get().tabs.find((entry) => entry.id === tabId);
          if (!tab || tab.readOnly) return;
          const content = get().buffers[tabId];
          if (content === undefined) return;
          if (content === get().savedContent[tabId] && get().saveState[tabId] !== "error") {
            set((s) => ({ saveState: { ...s.saveState, [tabId]: "clean" } }));
            return;
          }

          set((s) => ({ saveState: { ...s.saveState, [tabId]: "saving" } }));
          try {
            inFlight.set(tab.path, content);
            await fileApi.write(tab.path, content);
            // file_write acknowledges the in-memory update, not the disk write. Identical
            // content may emit no file:saved event, so consult the backend snapshot.
            const snapshot = await fileApi.snapshot(tab.path);
            if (!snapshot.dirty) {
              const current = get().buffers[tabId];
              set((s) => ({
                savedContent: { ...s.savedContent, [tabId]: content },
                saveState: { ...s.saveState, [tabId]: current === content ? "clean" : "pending" },
              }));
              if (current === content) inFlight.delete(tab.path);
              else scheduleFlush(tabId);
            }
          } catch (error) {
            inFlight.delete(tab.path);
            set((s) => ({ saveState: { ...s.saveState, [tabId]: "error" } }));
            useNoticesStore.getState().report(error, "save");
          }
        },

        flushAll: async () => { await Promise.all(get().tabs.map((tab) => get().flush(tab.id))); },

        reloadFromDisk: async (path) => {
          if (isImage(path)) return; // the asset cache reloads changed images
          const snapshot = await fileApi.snapshot(path);
          const id = tabIdOf("current", path);
          if (!get().tabs.some((tab) => tab.id === id)) return;
          clearTimeout(timers.get(id));
          timers.delete(id);
          inFlight.delete(path);
          set((s) => ({
            buffers: { ...s.buffers, [id]: snapshot.content },
            savedContent: { ...s.savedContent, [id]: snapshot.content },
            saveState: { ...s.saveState, [id]: "clean" },
            tabs: s.tabs.map((tab) => tab.id === id ? { ...tab, readOnly: snapshot.read_only } : tab),
          }));
          patchPreviews(path, snapshot.content);
        },

        returnToPresent: async (tabId) => {
          const tab = get().tabs.find((entry) => entry.id === tabId);
          if (!tab) return;
          await get().close(tabId);
          await get().open(tab.currentPath ?? tab.path);
        },

        renamePaths: (from, to) => {
          const remap = (path: string) => pathMatches(path, from) ? `${to}${path.slice(from.length)}` : path;
          set((s) => {
            const idMap = new Map<string, string>();
            const tabs = s.tabs.map((tab) => {
              if (tab.kind === "current" && pathMatches(tab.path, from)) {
                const path = remap(tab.path);
                const id = tabIdOf(tab.kind, path);
                idMap.set(tab.id, id);
                return { ...tab, id, path, label: basename(path) };
              }
              if (tab.kind === "parallel" && tab.currentPath && pathMatches(tab.currentPath, from)) {
                return { ...tab, currentPath: remap(tab.currentPath) };
              }
              return tab;
            });
            const moveRecord = <T,>(record: Record<string, T>) => {
              const next: Record<string, T> = {};
              for (const [key, value] of Object.entries(record)) next[idMap.get(key) ?? key] = value;
              return next;
            };
            return {
              tabs,
              activeTabId: s.activeTabId ? idMap.get(s.activeTabId) ?? s.activeTabId : null,
              buffers: moveRecord(s.buffers),
              savedContent: moveRecord(s.savedContent),
              saveState: moveRecord(s.saveState),
            };
          });
          for (const [oldId, timer] of [...timers.entries()]) {
            if (!oldId.startsWith("current:")) continue;
            const oldPath = oldId.slice("current:".length);
            if (!pathMatches(oldPath, from)) continue;
            const newId = tabIdOf("current", remap(oldPath));
            clearTimeout(timer);
            timers.delete(oldId);
            timers.set(newId, setTimeout(() => { void get().flush(newId); }, AUTOSAVE_MS));
          }
          for (const [oldPath, content] of [...inFlight.entries()]) {
            if (pathMatches(oldPath, from)) {
              inFlight.delete(oldPath);
              inFlight.set(remap(oldPath), content);
            }
          }
        },

        onFileSaved: async (path) => {
          const id = tabIdOf("current", path);
          if (!get().tabs.some((tab) => tab.id === id) || inFlight.get(path) === undefined) return;
          let snapshot: Awaited<ReturnType<typeof fileApi.snapshot>>;
          try {
            snapshot = await fileApi.snapshot(path);
          } catch (error) {
            useNoticesStore.getState().report(error, "save-confirmation");
            return;
          }
          // A delayed event for an older write may arrive while a newer buffer is pending.
          // Only call the tab clean when the backend confirms the current snapshot is durable.
          if (snapshot.dirty) return;
          const state = get();
          if (!state.tabs.some((tab) => tab.id === id)) { inFlight.delete(path); return; }
          inFlight.delete(path);
          const unchanged = state.buffers[id] === snapshot.content;
          set((s) => ({
            savedContent: { ...s.savedContent, [id]: snapshot.content },
            saveState: { ...s.saveState, [id]: unchanged ? "clean" : "pending" },
          }));
          if (!unchanged) scheduleFlush(id);
        },

        onSaveFailed: (path, kind, message) => {
          if (!path) return;
          inFlight.delete(path);
          const id = tabIdOf("current", path);
          if (get().tabs.some((tab) => tab.id === id)) {
            set((s) => ({ saveState: { ...s.saveState, [id]: "error" } }));
          }
          // A drift failure is followed by file:conflict, which owns the user-facing flow.
          if (kind !== "drift_detected") {
            toast.error("Could not save file", { description: message || kind.replace(/_/g, " ") });
          }
        },

        onExternalChange: (path, kind) => {
          const id = tabIdOf("current", path);
          const state = get();
          if (!state.tabs.some((tab) => tab.id === id)) return;
          if (state.saveState[id] !== "clean") return;
          if (kind === "Removed") void get().close(id);
          else void get().reloadFromDisk(path).catch((error) => useNoticesStore.getState().report(error, "external-change"));
        },
      };
    },
    { name: "editor" },
  ),
);

onBeforeProjectClose(() => useEditorStore.getState().flushAll());
onProjectClosed(() => {
  timers.forEach(clearTimeout); timers.clear(); inFlight.clear();
  useEditorStore.setState({ tabs: [], activeTabId: null, buffers: {}, savedContent: {}, saveState: {} });
  useUiConfigStore.getState().setEditorVisible(false);
});

if (typeof window !== "undefined") {
  window.addEventListener("beforeunload", () => { void useEditorStore.getState().flushAll(); });
}
