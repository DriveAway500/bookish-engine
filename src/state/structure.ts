import { create } from "zustand";
import { devtools, persist } from "zustand/middleware";
import { canvasApi, fileApi } from "@/backend";
import type { CanvasMeta, Connection, PieceLayout } from "./types";
import { useNoticesStore } from "./notices";
import { onBeforeProjectClose, onProjectClosed } from "./lifecycle";
import { excerptOf, titleOf, countWords } from "@/lib/words";
import { basename } from "@/lib/paths";

export interface Excerpt { title: string; excerpt: string; words: number }
export type CanvasTool = "select" | "hand";

const SAVE_MS = 500;
export const DEFAULT_PIECE = { w: 264, h: 168 };
const emptyView = { pan_x: 0, pan_y: 0, zoom: 1 };

interface StructureState {
  selectedFolder: string | null;
  canvas: CanvasMeta | null;
  canvasDirty: boolean;
  canvasLoading: boolean;
  selection: string[];
  tool: CanvasTool;
  excerpts: Record<string, Excerpt>;
  selectFolder: (folder: string, files?: string[]) => Promise<void>;
  reloadCanvas: () => Promise<void>;
  updatePiece: (path: string, patch: Partial<PieceLayout>) => void;
  addPiece: (path: string, at?: { x: number; y: number }) => void;
  removePiece: (path: string) => void;
  addConnection: (from: string, to: string, label?: string) => number | null;
  updateConnection: (id: number, patch: Partial<Omit<Connection, "id">>) => void;
  removeConnection: (id: number) => void;
  setViewState: (pan: { x: number; y: number }, zoom: number) => void;
  setSelection: (paths: string[]) => void;
  setTool: (t: CanvasTool) => void;
  flush: () => Promise<void>;
  loadExcerpts: (paths: string[]) => Promise<void>;
  patchExcerpt: (path: string, content: string) => void;
}

let timer: ReturnType<typeof setTimeout> | undefined;
let inflight: Promise<void> | null = null;
let rerun = false;
let knownFiles: string[] = [];

/** Files of the folder that are not yet on the canvas are laid out virtually; they persist on first edit. */
function withAutoLayout(meta: CanvasMeta, files: string[]): CanvasMeta {
  const pieces = { ...meta.pieces };
  let i = Object.keys(pieces).length;
  for (const f of files) {
    if (pieces[f]) continue;
    pieces[f] = { x: 48 + (i % 3) * 312, y: 96 + Math.floor(i / 3) * 224, ...DEFAULT_PIECE, collapsed: false };
    i += 1;
  }
  return { ...meta, pieces, view_state: meta.view_state ?? emptyView };
}

export const useStructureStore = create<StructureState>()(
  devtools(
    persist(
      (set, get) => {
        const schedule = () => { clearTimeout(timer); timer = setTimeout(() => { void get().flush(); }, SAVE_MS); };
        const mutate = (fn: (c: CanvasMeta) => CanvasMeta) => {
          const c = get().canvas;
          if (!c) return;
          set({ canvas: fn(c), canvasDirty: true });
          schedule();
        };
        const load = async (folder: string) => {
          set({ canvasLoading: true });
          try {
            const meta = await canvasApi.load(folder);
            if (get().selectedFolder !== folder) return;
            const merged = withAutoLayout(meta, knownFiles);
            set({ canvas: merged, canvasDirty: false, canvasLoading: false });
            void get().loadExcerpts(Object.keys(merged.pieces));
          } catch (e) {
            set({ canvas: null, canvasLoading: false });
            useNoticesStore.getState().report(e, "canvas");
          }
        };
        return {
          selectedFolder: null, canvas: null, canvasDirty: false, canvasLoading: false, selection: [], tool: "select", excerpts: {},

          selectFolder: async (folder, files = []) => {
            await get().flush(); // never lose edits when switching folders
            knownFiles = files;
            set({ selectedFolder: folder, selection: [] });
            await load(folder);
          },
          reloadCanvas: async () => { const f = get().selectedFolder; if (f) { await get().flush(); await load(f); } },

          updatePiece: (path, patch) => mutate((c) => (c.pieces[path] ? { ...c, pieces: { ...c.pieces, [path]: { ...c.pieces[path], ...patch } } } : c)),
          addPiece: (path, at) =>
            mutate((c) => ({ ...c, pieces: { ...c.pieces, [path]: { x: at?.x ?? 80, y: at?.y ?? 80, ...DEFAULT_PIECE, collapsed: false } } })),
          removePiece: (path) =>
            mutate((c) => {
              const pieces = { ...c.pieces };
              delete pieces[path];
              return { ...c, pieces, connections: c.connections.filter((k) => k.from !== path && k.to !== path) };
            }),

          addConnection: (from, to, label = "") => {
            const c = get().canvas;
            if (!c || from === to) return null;
            const id = c.connections.reduce((m, k) => Math.max(m, k.id), 0) + 1;
            mutate((cv) => ({ ...cv, connections: [...cv.connections, { id, from, to, label }] }));
            return id;
          },
          updateConnection: (id, patch) => mutate((c) => ({ ...c, connections: c.connections.map((k) => (k.id === id ? { ...k, ...patch } : k)) })),
          removeConnection: (id) => mutate((c) => ({ ...c, connections: c.connections.filter((k) => k.id !== id) })),

          setViewState: (pan, zoom) => mutate((c) => ({ ...c, view_state: { pan_x: pan.x, pan_y: pan.y, zoom } })),
          setSelection: (selection) => set({ selection }),
          setTool: (tool) => set({ tool }),

          /** Single-flight: concurrent callers share one promise; edits made while saving trigger one more pass. */
          flush: () => {
            clearTimeout(timer);
            if (inflight) { rerun = true; return inflight; }
            inflight = (async () => {
              do {
                rerun = false;
                const { canvas, selectedFolder, canvasDirty } = get();
                if (!canvas || !selectedFolder || !canvasDirty) break;
                set({ canvasDirty: false });
                try { await canvasApi.save(selectedFolder, canvas); }
                catch (e) { set({ canvasDirty: true }); useNoticesStore.getState().report(e, "canvas-save"); break; }
              } while (rerun || get().canvasDirty);
            })().finally(() => { inflight = null; });
            return inflight;
          },

          loadExcerpts: async (paths) => {
            const missing = paths.filter((p) => !get().excerpts[p]);
            const res = await Promise.allSettled(missing.map((p) => fileApi.read(p)));
            const next: Record<string, Excerpt> = {};
            res.forEach((r, i) => {
              if (r.status === "fulfilled") next[missing[i]] = { title: titleOf(r.value, basename(missing[i])), excerpt: excerptOf(r.value), words: countWords(r.value) };
            });
            set((s) => ({ excerpts: { ...s.excerpts, ...next } }));
          },
          patchExcerpt: (path, content) => {
            if (!get().excerpts[path]) return;
            set((s) => ({ excerpts: { ...s.excerpts, [path]: { title: titleOf(content, basename(path)), excerpt: excerptOf(content), words: countWords(content) } } }));
          },
        };
      },
      { name: "mosaicplus.structure", partialize: (s) => ({ selectedFolder: s.selectedFolder }) },
    ),
    { name: "structure" },
  ),
);

onBeforeProjectClose(() => useStructureStore.getState().flush());
onProjectClosed(() => { clearTimeout(timer); useStructureStore.setState({ selectedFolder: null, canvas: null, canvasDirty: false, selection: [], excerpts: {} }); });
