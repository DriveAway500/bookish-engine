import { create } from "zustand";
import { devtools } from "zustand/middleware";
import { fileApi } from "@/backend";
import type { ExternalKind } from "./types";
import { useUiConfigStore } from "./uiConfig";
import { useNoticesStore } from "./notices";
import { useStructureStore } from "./structure";
import { useBookStore } from "./book";
import { onBeforeProjectClose, onProjectClosed } from "./lifecycle";
import { basename } from "@/lib/paths";
import { arrayMove } from "@/lib/utils";

export type SaveState = "clean" | "pending" | "saving" | "error";
export interface Tab {
  id: string;
  path: string;
  kind: "current" | "parallel";
  label: string;
  readOnly: boolean;
  pinned?: boolean;
  /** Short commit hash for parallel versions. */
  hash?: string;
  /** For parallel tabs: the path of the same file in the present project. */
  currentPath?: string;
}
export interface OpenOptions { kind?: Tab["kind"]; label?: string; readOnly?: boolean; hash?: string; currentPath?: string }

const AUTOSAVE_MS = 300;
export const tabIdOf = (kind: Tab["kind"], path: string) => `${kind}:${path}`;
const timers = new Map<string, ReturnType<typeof setTimeout>>();
/** Last content handed to the backend per path; confirmed by `file:saved`. */
const inFlight = new Map<string, string>();

interface EditorState {
  tabs: Tab[];
  activeTabId: string | null;
  buffers: Record<string, string>;
  savedContent: Record<string, string>;
  saveState: Record<string, SaveState>;
  open: (path: string, opts?: OpenOptions) => Promise<string>;
  close: (tabId: string) => Promise<void>;
  closeOthers: (tabId: string) => Promise<void>;
  closeAll: () => Promise<void>;
  closeByPath: (path: string) => Promise<void>;
  activate: (tabId: string) => void;
  togglePin: (tabId: string) => void;
  reorder: (fromId: string, toId: string) => void;
  setBuffer: (tabId: string, content: string) => void;
  flush: (tabId: string) => Promise<void>;
  flushAll: () => Promise<void>;
  reloadFromDisk: (path: string) => Promise<void>;
  returnToPresent: (tabId: string) => Promise<void>;
  onFileSaved: (path: string) => void;
  onExternalChange: (path: string, kind: ExternalKind) => void;
}

const patchPreviews = (path: string, content: string) => {
  useStructureStore.getState().patchExcerpt(path, content);
  useBookStore.getState().patchDoc(path, content);
};

export const useEditorStore = create<EditorState>()(
  devtools(
    (set, get) => ({
      tabs: [], activeTabId: null, buffers: {}, savedContent: {}, saveState: {},

      open: async (path, opts = {}) => {
        const kind = opts.kind ?? "current";
        const id = tabIdOf(kind, path);
        if (!get().tabs.some((t) => t.id === id)) {
          let content: string;
          try { content = await fileApi.read(path); }
          catch (e) { useNoticesStore.getState().report(e, "open-file"); throw e; }
          const tab: Tab = { id, path, kind, label: opts.label ?? basename(path), readOnly: opts.readOnly ?? kind === "parallel", hash: opts.hash, currentPath: opts.currentPath };
          set((s) => s.tabs.some((t) => t.id === id) ? s : ({
            tabs: [...s.tabs, tab],
            buffers: { ...s.buffers, [id]: content },
            savedContent: { ...s.savedContent, [id]: content },
            saveState: { ...s.saveState, [id]: "clean" },
          }));
        }
        set({ activeTabId: id });
        useUiConfigStore.getState().setEditorVisible(true);
        return id;
      },

      close: async (tabId) => {
        await get().flush(tabId);
        const { tabs, activeTabId } = get();
        const idx = tabs.findIndex((t) => t.id === tabId);
        if (idx < 0) return;
        const next = tabs.filter((t) => t.id !== tabId);
        const rest = (o: Record<string, unknown>) => Object.fromEntries(Object.entries(o).filter(([k]) => k !== tabId));
        const nextActive = activeTabId === tabId ? (next[idx] ?? next[idx - 1] ?? null)?.id ?? null : activeTabId;
        set((s) => ({
          tabs: next, activeTabId: nextActive,
          buffers: rest(s.buffers) as Record<string, string>,
          savedContent: rest(s.savedContent) as Record<string, string>,
          saveState: rest(s.saveState) as Record<string, SaveState>,
        }));
        // Closing the last tab closes the panel; closing the panel never closes tabs.
        if (next.length === 0) useUiConfigStore.getState().setEditorVisible(false);
      },

      closeOthers: async (tabId) => { for (const t of get().tabs) if (t.id !== tabId && !t.pinned) await get().close(t.id); get().activate(tabId); },
      closeAll: async () => { for (const t of [...get().tabs]) if (!t.pinned) await get().close(t.id); },
      closeByPath: async (path) => { for (const t of get().tabs.filter((x) => x.path === path)) await get().close(t.id); },

      activate: (tabId) => { set({ activeTabId: tabId }); useUiConfigStore.getState().setEditorVisible(true); },
      togglePin: (tabId) => set((s) => ({ tabs: s.tabs.map((t) => (t.id === tabId ? { ...t, pinned: !t.pinned } : t)) })),
      reorder: (fromId, toId) =>
        set((s) => ({ tabs: arrayMove(s.tabs, s.tabs.findIndex((t) => t.id === fromId), s.tabs.findIndex((t) => t.id === toId)) })),

      setBuffer: (tabId, content) => {
        const tab = get().tabs.find((t) => t.id === tabId);
        if (!tab || tab.readOnly) return;
        clearTimeout(timers.get(tabId));
        const same = content === get().savedContent[tabId];
        set((s) => ({ buffers: { ...s.buffers, [tabId]: content }, saveState: { ...s.saveState, [tabId]: same ? "clean" : "pending" } }));
        patchPreviews(tab.path, content);
        if (!same) timers.set(tabId, setTimeout(() => { void get().flush(tabId); }, AUTOSAVE_MS));
      },

      flush: async (tabId) => {
        clearTimeout(timers.get(tabId));
        timers.delete(tabId);
        const tab = get().tabs.find((t) => t.id === tabId);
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
          // "Saved" is only shown once `file:saved` arrives (see onFileSaved).
        } catch (e) {
          set((s) => ({ saveState: { ...s.saveState, [tabId]: "error" } }));
          useNoticesStore.getState().report(e, "save");
        }
      },

      flushAll: async () => { await Promise.all(get().tabs.map((t) => get().flush(t.id))); },

      reloadFromDisk: async (path) => {
        const content = await fileApi.read(path);
        const id = tabIdOf("current", path);
        if (!get().tabs.some((t) => t.id === id)) return;
        clearTimeout(timers.get(id));
        set((s) => ({ buffers: { ...s.buffers, [id]: content }, savedContent: { ...s.savedContent, [id]: content }, saveState: { ...s.saveState, [id]: "clean" } }));
        patchPreviews(path, content);
      },

      returnToPresent: async (tabId) => {
        const tab = get().tabs.find((t) => t.id === tabId);
        if (!tab) return;
        await get().close(tabId);
        await get().open(tab.currentPath ?? tab.path);
      },

      onFileSaved: (path) => {
        const id = tabIdOf("current", path);
        const written = inFlight.get(path);
        const s = get();
        if (!s.tabs.some((t) => t.id === id) || written === undefined) return;
        set({
          savedContent: { ...s.savedContent, [id]: written },
          saveState: { ...s.saveState, [id]: s.buffers[id] === written ? "clean" : s.saveState[id] },
        });
      },

      onExternalChange: (path, kind) => {
        const id = tabIdOf("current", path);
        const s = get();
        if (!s.tabs.some((t) => t.id === id)) return;
        // Dirty buffers are handled by the conflict flow; clean ones simply follow the disk.
        if (s.saveState[id] !== "clean") return;
        if (kind === "Removed") void get().close(id);
        else void get().reloadFromDisk(path).catch((e) => useNoticesStore.getState().report(e, "external-change"));
      },
    }),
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
