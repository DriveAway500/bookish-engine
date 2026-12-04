import { create } from "zustand";
import { devtools, persist } from "zustand/middleware";
import { canvasApi, fileApi, MosaicBackendError } from "@/backend";
import type { CanvasMeta, Connection, EdgeResolution, PieceLayout } from "./types";
import { useNoticesStore } from "./notices";
import { useProjectStore } from "./project";
import { onBeforeProjectClose, onProjectClosed } from "./lifecycle";
import { excerptOf, titleOf, countWords } from "@/lib/words";
import { basename, isDirectChild, isHidden, isMarkdown, pathMatches } from "@/lib/paths";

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
  edgeResolutions: EdgeResolution[];
  refreshEdgeResolutions: () => Promise<void>;
  selection: string[];
  tool: CanvasTool;
  excerpts: Record<string, Excerpt>;
  selectFolder: (folder: string, files?: string[]) => Promise<void>;
  reloadCanvas: () => Promise<void>;
  recreateFromVirtualLayout: () => Promise<void>;
  renamePaths: (from: string, to: string) => void;
  removePaths: (path: string) => void;
  updatePiece: (path: string, patch: Partial<PieceLayout>) => void;
  addPiece: (path: string, at?: { x: number; y: number }) => void;
  removePiece: (path: string) => void;
  addConnection: (from: string, to: string, label?: string) => number | null;
  updateConnection: (id: number, patch: Partial<Omit<Connection, "id">>) => void;
  removeConnection: (id: number) => void;
  setViewState: (pan: { x: number; y: number }, zoom: number) => void;
  setSelection: (paths: string[]) => void;
  setTool: (tool: CanvasTool) => void;
  flush: () => Promise<void>;
  loadExcerpts: (paths: string[]) => Promise<void>;
  patchExcerpt: (path: string, content: string) => void;
}

let timer: ReturnType<typeof setTimeout> | undefined;
let edgeTimer: ReturnType<typeof setTimeout> | undefined;
let edgeRequestId = 0;
let inflight: Promise<void> | null = null;
let rerun = false;
let knownFiles: string[] = [];

function emptyCanvas(folder: string): CanvasMeta {
  return { folder, schema_version: 1, pieces: {}, connections: [], view_state: emptyView };
}

/** Canvas files and non-empty directories without a saved layout receive a virtual grid. */
function withAutoLayout(meta: CanvasMeta, files: string[]): CanvasMeta {
  const pieces = { ...meta.pieces };
  let index = Object.keys(pieces).length;
  for (const path of files) {
    if (pieces[path]) continue;
    pieces[path] = {
      x: 48 + (index % 3) * 312,
      y: 96 + Math.floor(index / 3) * 224,
      ...DEFAULT_PIECE,
      collapsed: false,
    };
    index += 1;
  }
  return { ...meta, pieces, view_state: meta.view_state ?? emptyView };
}

function validCanvas(meta: CanvasMeta): boolean {
  const values = Object.values(meta.pieces);
  if (values.some((piece) =>
    ![piece.x, piece.y, piece.w, piece.h].every(Number.isFinite) || piece.w <= 0 || piece.h <= 0)) return false;
  if (![meta.view_state.pan_x, meta.view_state.pan_y, meta.view_state.zoom].every(Number.isFinite) || meta.view_state.zoom <= 0) return false;
  const ids = new Set<number>();
  for (const connection of meta.connections) {
    if (!Number.isSafeInteger(connection.id) || connection.id < 0 || ids.has(connection.id)) return false;
    if (!meta.pieces[connection.from] || !meta.pieces[connection.to] || connection.label.length > 500) return false;
    ids.add(connection.id);
  }
  return true;
}

function pruneMissingPieces(meta: CanvasMeta, projectFiles: Set<string>): CanvasMeta {
  const pieces = Object.fromEntries(Object.entries(meta.pieces).filter(([path]) => projectFiles.has(path)));
  const connections = meta.connections.filter((connection) => pieces[connection.from] && pieces[connection.to]);
  if (Object.keys(pieces).length === Object.keys(meta.pieces).length && connections.length === meta.connections.length) return meta;
  return { ...meta, pieces, connections };
}

export const useStructureStore = create<StructureState>()(
  devtools(
    persist(
      (set, get) => {
        const schedule = () => {
          clearTimeout(timer);
          timer = setTimeout(() => { void get().flush(); }, SAVE_MS);
        };
        const mutate = (update: (canvas: CanvasMeta) => CanvasMeta) => {
          const canvas = get().canvas;
          if (!canvas) return;
          const next = update(canvas);
          if (!validCanvas(next)) {
            useNoticesStore.getState().report(new Error("The canvas change contains invalid dimensions, coordinates, zoom, or connections."), "canvas-validation");
            return;
          }
          edgeRequestId += 1;
          set({ canvas: next, canvasDirty: true, edgeResolutions: [] });
          schedule();
          clearTimeout(edgeTimer);
          edgeTimer = setTimeout(() => { void get().refreshEdgeResolutions(); }, 350);
        };

        const load = async (folder: string) => {
          if (!folder) {
            set({ canvas: null, canvasDirty: false, canvasLoading: false });
            return;
          }
          set({ canvasLoading: true });
          try {
            const meta = await canvasApi.load(folder);
            if (get().selectedFolder !== folder) return;
            const merged = withAutoLayout(meta, knownFiles);
            const cleaned = pruneMissingPieces(merged, new Set(knownFiles));
            set({ canvas: cleaned, canvasDirty: cleaned !== merged, canvasLoading: false });
            if (cleaned !== merged) schedule();
            const filePaths = Object.keys(cleaned.pieces).filter((path) =>
              useProjectStore.getState().tree.some((entry) => entry.kind === "File" && entry.path === path),
            );
            void get().loadExcerpts(filePaths);
            void get().refreshEdgeResolutions();
          } catch (error) {
            if (get().selectedFolder !== folder) return;
            if (error instanceof MosaicBackendError && error.code === "NOT_FOUND") {
              const virtual = withAutoLayout(emptyCanvas(folder), knownFiles);
              set({ canvas: virtual, canvasDirty: false, canvasLoading: false });
              const filePaths = Object.keys(virtual.pieces).filter((path) =>
                useProjectStore.getState().tree.some((entry) => entry.kind === "File" && entry.path === path),
              );
              void get().loadExcerpts(filePaths);
              void get().refreshEdgeResolutions();
              return;
            }
            if (error instanceof MosaicBackendError && error.code === "INVALID_METADATA") {
              const virtual = withAutoLayout(emptyCanvas(folder), knownFiles);
              set({ canvas: virtual, canvasDirty: false, canvasLoading: false });
              const filePaths = Object.keys(virtual.pieces).filter((path) =>
                useProjectStore.getState().tree.some((entry) => entry.kind === "File" && entry.path === path),
              );
              void get().loadExcerpts(filePaths);
              void get().refreshEdgeResolutions();
              useNoticesStore.getState().report(error, "canvas-load-invalid");
              return;
            }
            set({ canvas: null, canvasLoading: false });
            useNoticesStore.getState().report(error, "canvas-load");
          }
        };

        return {
          selectedFolder: null, canvas: null, canvasDirty: false, canvasLoading: false,
          edgeResolutions: [], selection: [], tool: "select", excerpts: {},

          refreshEdgeResolutions: async () => {
            const folder = get().selectedFolder;
            if (!folder) { set({ edgeResolutions: [] }); return; }
            const requestId = ++edgeRequestId;
            try {
              await get().flush();
              const report = await canvasApi.readingOrder(folder);
              if (requestId === edgeRequestId && get().selectedFolder === folder) {
                set({ edgeResolutions: report.edge_resolutions });
              }
            } catch {
              if (requestId === edgeRequestId && get().selectedFolder === folder) set({ edgeResolutions: [] });
            }
          },

          selectFolder: async (folder, files = []) => {
            await get().flush();
            knownFiles = files;
            edgeRequestId += 1;
            set({ selectedFolder: folder, selection: [], edgeResolutions: [] });
            await load(folder);
          },
          reloadCanvas: async () => {
            const folder = get().selectedFolder;
            if (folder === null || folder === "") return;
            await get().flush();
            await load(folder);
          },
          recreateFromVirtualLayout: async () => {
            const folder = get().selectedFolder;
            const canvas = get().canvas;
            if (!folder || !canvas) return;
            try {
              const valid = withAutoLayout({ ...canvas, folder }, knownFiles);
              if (!validCanvas(valid)) throw new Error("The virtual canvas contains invalid data.");
              await canvasApi.save(folder, valid);
              set({ canvas: valid, canvasDirty: false });
              void get().refreshEdgeResolutions();
              useNoticesStore.getState().dismiss();
            } catch (error) {
              useNoticesStore.getState().report(error, "canvas-save");
            }
          },

          renamePaths: (from, to) => {
            const remap = (path: string) => pathMatches(path, from) ? `${to}${path.slice(from.length)}` : path;
            const state = get();
            const canvas = state.canvas;
            const canvasAffected = Boolean(canvas && (
              pathMatches(canvas.folder, from) || Object.keys(canvas.pieces).some((path) => pathMatches(path, from))
            ));
            const nextCanvas = canvas && canvasAffected ? {
              ...canvas,
              folder: remap(canvas.folder),
              pieces: Object.fromEntries(Object.entries(canvas.pieces).map(([path, layout]) => [remap(path), layout])),
              connections: canvas.connections.map((connection) => ({
                ...connection, from: remap(connection.from), to: remap(connection.to),
              })),
            } : canvas;
            const excerpts = Object.fromEntries(Object.entries(state.excerpts).map(([path, excerpt]) => [remap(path), excerpt]));
            knownFiles = knownFiles.map(remap);
            const selectedFolder = state.selectedFolder !== null ? remap(state.selectedFolder) : null;
            set({
              selectedFolder,
              canvas: nextCanvas,
              canvasDirty: state.canvasDirty || canvasAffected,
              excerpts,
              selection: state.selection.map(remap),
              edgeResolutions: [],
            });
            if (canvasAffected) { schedule(); void get().refreshEdgeResolutions(); }
          },

          removePaths: (path) => {
            const state = get();
            knownFiles = knownFiles.filter((entry) => !pathMatches(entry, path));
            const selectedRemoved = state.selectedFolder !== null && pathMatches(state.selectedFolder, path);
            if (selectedRemoved) {
              edgeRequestId += 1;
              set({ selectedFolder: null, canvas: null, canvasDirty: false, selection: [], excerpts: {}, edgeResolutions: [] });
              return;
            }
            if (!state.canvas) {
              set({ excerpts: Object.fromEntries(Object.entries(state.excerpts).filter(([entry]) => !pathMatches(entry, path))) });
              return;
            }
            const pieces = Object.fromEntries(Object.entries(state.canvas.pieces).filter(([entry]) => !pathMatches(entry, path)));
            const connections = state.canvas.connections.filter((connection) => pieces[connection.from] && pieces[connection.to]);
            const changed = Object.keys(pieces).length !== Object.keys(state.canvas.pieces).length || connections.length !== state.canvas.connections.length;
            set({
              canvas: changed ? { ...state.canvas, pieces, connections } : state.canvas,
              canvasDirty: state.canvasDirty || changed,
              selection: state.selection.filter((entry) => !pathMatches(entry, path)),
              excerpts: Object.fromEntries(Object.entries(state.excerpts).filter(([entry]) => !pathMatches(entry, path))),
              edgeResolutions: changed ? [] : state.edgeResolutions,
            });
            if (changed) { schedule(); void get().refreshEdgeResolutions(); }
          },

          updatePiece: (path, patch) => mutate((canvas) => canvas.pieces[path] ? {
            ...canvas, pieces: { ...canvas.pieces, [path]: { ...canvas.pieces[path], ...patch } },
          } : canvas),
          addPiece: (path, at) => mutate((canvas) => ({
            ...canvas,
            pieces: {
              ...canvas.pieces,
              [path]: { x: at?.x ?? 80, y: at?.y ?? 80, ...DEFAULT_PIECE, collapsed: false },
            },
          })),
          removePiece: (path) => mutate((canvas) => {
            const pieces = { ...canvas.pieces };
            delete pieces[path];
            return { ...canvas, pieces, connections: canvas.connections.filter((connection) => connection.from !== path && connection.to !== path) };
          }),

          addConnection: (from, to, label = "") => {
            const canvas = get().canvas;
            if (!canvas || from === to || !canvas.pieces[from] || !canvas.pieces[to] || label.length > 500) return null;
            const id = canvas.connections.reduce((max, connection) => Math.max(max, connection.id), 0) + 1;
            if (!Number.isSafeInteger(id)) return null;
            mutate((current) => ({ ...current, connections: [...current.connections, { id, from, to, label }] }));
            return id;
          },
          updateConnection: (id, patch) => mutate((canvas) => ({
            ...canvas,
            connections: canvas.connections.map((connection) => connection.id === id ? { ...connection, ...patch } : connection),
          })),
          removeConnection: (id) => mutate((canvas) => ({
            ...canvas, connections: canvas.connections.filter((connection) => connection.id !== id),
          })),

          setViewState: (pan, zoom) => {
            if (![pan.x, pan.y, zoom].every(Number.isFinite) || zoom <= 0) return;
            mutate((canvas) => ({ ...canvas, view_state: { pan_x: pan.x, pan_y: pan.y, zoom } }));
          },
          setSelection: (selection) => set({ selection }),
          setTool: (tool) => set({ tool }),

          /** Single-flight autosave. The backend creates metadata on the first successful save. */
          flush: () => {
            clearTimeout(timer);
            if (inflight) { rerun = true; return inflight; }
            inflight = (async () => {
              do {
                rerun = false;
                const { canvas, selectedFolder, canvasDirty } = get();
                if (!canvas || !selectedFolder || !canvasDirty) break;

                const tree = useProjectStore.getState().tree;
                const markdownFiles = tree
                  .filter((entry) => entry.kind === "File" && isMarkdown(entry.path) && !isHidden(entry.path))
                  .map((entry) => entry.path);
                const nonEmptyDirectories = tree
                  .filter((entry) => entry.kind === "Dir" && !isHidden(entry.path))
                  .filter((directory) => markdownFiles.some((path) => path.startsWith(`${directory.path}/`)))
                  .map((entry) => entry.path);
                const directMarkdownFiles = markdownFiles.filter((path) => isDirectChild(path, selectedFolder));
                const directNonEmptyDirectories = nonEmptyDirectories.filter((path) => isDirectChild(path, selectedFolder));
                const files = new Set([...directMarkdownFiles, ...directNonEmptyDirectories]);
                const cleanCanvas = pruneMissingPieces(canvas, files);
                if (!validCanvas(cleanCanvas)) {
                  set({ canvasDirty: true });
                  useNoticesStore.getState().report(new Error("Canvas metadata failed local validation."), "canvas-validation");
                  break;
                }
                set({ canvas: cleanCanvas, canvasDirty: false });
                try {
                  await canvasApi.save(selectedFolder, cleanCanvas);
                } catch (error) {
                  set({ canvasDirty: true });
                  useNoticesStore.getState().report(error, "canvas-save");
                  break;
                }
              } while (rerun || get().canvasDirty);
            })().finally(() => { inflight = null; });
            return inflight;
          },

          loadExcerpts: async (paths) => {
            const filePaths = new Set(useProjectStore.getState().tree
              .filter((entry) => entry.kind === "File")
              .map((entry) => entry.path));
            const missing = paths.filter((path) => filePaths.has(path) && !get().excerpts[path]);
            const results = await Promise.allSettled(missing.map((path) => fileApi.read(path)));
            const next: Record<string, Excerpt> = {};
            results.forEach((result, index) => {
              if (result.status === "fulfilled") {
                next[missing[index]] = {
                  title: titleOf(result.value, basename(missing[index])),
                  excerpt: excerptOf(result.value),
                  words: countWords(result.value),
                };
              }
            });
            set((state) => ({ excerpts: { ...state.excerpts, ...next } }));
          },
          patchExcerpt: (path, content) => {
            if (!get().excerpts[path]) return;
            set((state) => ({ excerpts: {
              ...state.excerpts,
              [path]: { title: titleOf(content, basename(path)), excerpt: excerptOf(content), words: countWords(content) },
            } }));
          },
        };
      },
      { name: "mosaicplus.structure", partialize: (state) => ({ selectedFolder: state.selectedFolder }) },
    ),
    { name: "structure" },
  ),
);

onBeforeProjectClose(() => useStructureStore.getState().flush());
onProjectClosed(() => {
  clearTimeout(timer);
  clearTimeout(edgeTimer);
  timer = undefined;
  edgeTimer = undefined;
  edgeRequestId += 1;
  inflight = null;
  rerun = false;
  knownFiles = [];
  useStructureStore.setState({ selectedFolder: null, canvas: null, canvasDirty: false, selection: [], excerpts: {}, edgeResolutions: [] });
});
