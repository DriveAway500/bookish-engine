import { create } from "zustand";
import { devtools } from "zustand/middleware";
import { z } from "zod";
import { toast } from "sonner";
import { canvasApi, exportApi, fileApi, MosaicBackendError } from "@/backend";
import type { ExportReport, ExportWarning } from "./types";
import { useNoticesStore } from "./notices";
import { onBeforeProjectClose, onProjectClosed } from "./lifecycle";
import { basename, isImage, pathMatches, BOOK_FILE } from "@/lib/paths";
import { countWords, titleOf } from "@/lib/words";
import { useStructureStore } from "./structure";

export { BOOK_FILE };
const SAVE_MS = 400;

/** `book.json` — validated on load; unknown/invalid content falls back to an empty manuscript. */
const bookFileSchema = z.object({
  version: z.union([z.literal(1), z.literal(2)]),
  readingOrder: z.array(z.string()).optional(),
  sourceFolder: z.string().nullable().optional(),
  includeToc: z.boolean().default(true),
  numberChapters: z.boolean().default(true),
});

export interface BookDoc { text: string; title: string; words: number }
export type ExportFormat = "markdown" | "docx";

interface BookState {
  sourceFolder: string | null;
  readingOrder: string[];
  orderFolder: string | null;
  orderLoading: boolean;
  orderWarnings: ExportWarning[];
  includeToc: boolean;
  numberChapters: boolean;
  readingView: boolean;
  originLabels: boolean;
  saving: boolean;
  exporting: boolean;
  loaded: boolean;
  docs: Record<string, BookDoc>;
  load: () => Promise<void>;
  selectSource: (folder: string | null) => Promise<void>;
  refreshOrder: () => Promise<void>;
  renamePaths: (from: string, to: string) => void;
  removePaths: (path: string) => void;
  setOptions: (patch: Partial<Pick<BookState, "includeToc" | "numberChapters">>) => void;
  toggleReadingView: () => void;
  toggleOriginLabels: () => void;
  loadDocs: (paths: string[]) => Promise<void>;
  patchDoc: (path: string, content: string) => void;
  export: (format: ExportFormat, output: string) => Promise<ExportReport | null>;
}

let saveTimer: ReturnType<typeof setTimeout> | undefined;
let saveChain: Promise<void> = Promise.resolve();
let orderRequestId = 0;
/** Assigned while the store is created; lets lifecycle hooks flush a pending book.json write. */
let flushPersistFn: () => Promise<void> = async () => undefined;

export const useBookStore = create<BookState>()(
  devtools(
    (set, get) => {
      const writeNow = async () => {
        const { sourceFolder, includeToc, numberChapters } = get();
        const json = JSON.stringify({ version: 2, sourceFolder, includeToc, numberChapters }, null, 2);
        set({ saving: true });
        try {
          try {
            await fileApi.write(BOOK_FILE, json);
          } catch (error) {
            if (!(error instanceof MosaicBackendError) || error.code !== "NOT_FOUND") throw error;
            await fileApi.create(BOOK_FILE);
            await fileApi.write(BOOK_FILE, json);
          }
        } catch (e) { useNoticesStore.getState().report(e, "book-save"); }
        finally { set({ saving: false }); }
      };
      /** Debounced (400ms) and serialised so writes never overlap. */
      const persist = () => {
        clearTimeout(saveTimer);
        saveTimer = setTimeout(() => { saveChain = saveChain.then(writeNow); }, SAVE_MS);
      };
      const flushPersist = async () => {
        if (saveTimer) { clearTimeout(saveTimer); saveTimer = undefined; saveChain = saveChain.then(writeNow); }
        await saveChain;
      };
      flushPersistFn = flushPersist;

      const reloadOrder = async (folder: string | null) => {
        const requestId = ++orderRequestId;
        if (folder === null) {
          set({ readingOrder: [], docs: {}, orderFolder: null, orderLoading: false, orderWarnings: [] });
          return;
        }
        set({ orderLoading: true, orderWarnings: [] });
        try {
          const structure = useStructureStore.getState();
          if (structure.selectedFolder === folder) await structure.flush();
          const report = await canvasApi.readingOrder(folder);
          if (requestId !== orderRequestId || get().sourceFolder !== folder) return;
          set({ readingOrder: report.paths, orderWarnings: report.warnings, docs: {}, orderFolder: folder, orderLoading: false });
          await get().loadDocs(report.paths);
        } catch (error) {
          if (requestId !== orderRequestId) return;
          set({ readingOrder: [], docs: {}, orderFolder: folder, orderLoading: false, orderWarnings: [] });
          useNoticesStore.getState().report(error, "book-order");
        }
      };

      return {
        sourceFolder: null, readingOrder: [], orderFolder: null, orderLoading: false, orderWarnings: [],
        includeToc: true, numberChapters: true,
        readingView: false, originLabels: true, saving: false, exporting: false, loaded: false, docs: {},

        load: async () => {
          let raw: string;
          try {
            raw = await fileApi.read(BOOK_FILE);
          } catch (error) {
            if (error instanceof MosaicBackendError && error.code === "NOT_FOUND") {
              set({ sourceFolder: null, readingOrder: [], orderFolder: null, orderWarnings: [], docs: {}, includeToc: true, numberChapters: true, loaded: true });
              return;
            }
            useNoticesStore.getState().report(error, "book-load");
            set({ loaded: true });
            return;
          }

          let value: unknown;
          try {
            value = JSON.parse(raw);
          } catch {
            toast.warning("The book settings are not valid; starting with an empty reading order.");
            set({ sourceFolder: null, readingOrder: [], orderFolder: null, orderWarnings: [], docs: {}, includeToc: true, numberChapters: true, loaded: true });
            return;
          }

          const parsed = bookFileSchema.safeParse(value);
          if (!parsed.success) {
            toast.warning("The book settings are not valid; starting with an empty reading order.");
            set({ sourceFolder: null, readingOrder: [], orderFolder: null, orderWarnings: [], docs: {}, includeToc: true, numberChapters: true, loaded: true });
            return;
          }

          set({
            sourceFolder: parsed.data.version === 2 ? parsed.data.sourceFolder ?? null : null,
            readingOrder: [],
            orderFolder: null,
            orderWarnings: [],
            includeToc: parsed.data.includeToc,
            numberChapters: parsed.data.numberChapters,
            docs: {},
            loaded: true,
          });
        },

        selectSource: async (folder) => {
          set({ sourceFolder: folder, readingOrder: [], docs: {}, orderFolder: null, orderWarnings: [] });
          persist();
          await reloadOrder(folder);
        },
        refreshOrder: async () => reloadOrder(get().sourceFolder),
        renamePaths: (from, to) => {
          const remap = (path: string) => pathMatches(path, from) ? `${to}${path.slice(from.length)}` : path;
          set((s) => {
            const docs: Record<string, BookDoc> = {};
            for (const [path, doc] of Object.entries(s.docs)) docs[remap(path)] = doc;
            return {
              sourceFolder: s.sourceFolder !== null ? remap(s.sourceFolder) : null,
              readingOrder: s.readingOrder.map(remap),
              docs,
            };
          });
          persist();
          void get().refreshOrder();
        },
        removePaths: (path) => {
          const beforeState = get();
          const before = beforeState.readingOrder;
          const sourceFolder = beforeState.sourceFolder !== null && pathMatches(beforeState.sourceFolder, path)
            ? null
            : beforeState.sourceFolder;
          const readingOrder = before.filter((entry) => !pathMatches(entry, path));
          set((s) => ({
            sourceFolder,
            readingOrder: sourceFolder !== null ? readingOrder : [],
            orderFolder: sourceFolder !== null ? s.orderFolder : null,
            orderWarnings: sourceFolder !== null ? s.orderWarnings : [],
            docs: sourceFolder !== null
              ? Object.fromEntries(Object.entries(s.docs).filter(([entry]) => !pathMatches(entry, path)))
              : {},
          }));
          if (sourceFolder !== beforeState.sourceFolder) persist();
          else if (sourceFolder !== null && readingOrder.length !== before.length) void get().refreshOrder();
        },
        setOptions: (patch) => { set(patch); persist(); },
        toggleReadingView: () => set((s) => ({ readingView: !s.readingView })),
        toggleOriginLabels: () => set((s) => ({ originLabels: !s.originLabels })),

        loadDocs: async (paths) => {
          // Images have no text to load: the preview reads their bytes when they scroll into view.
          const missing = [...new Set(paths.filter((p) => !isImage(p) && !get().docs[p]))];
          const res = await Promise.allSettled(missing.map((p) => fileApi.read(p)));
          const next: Record<string, BookDoc> = {};
          res.forEach((r, i) => {
            if (r.status === "fulfilled") next[missing[i]] = { text: r.value, title: titleOf(r.value, basename(missing[i])), words: countWords(r.value) };
          });
          set((s) => ({ docs: { ...s.docs, ...Object.fromEntries(Object.entries(next).filter(([path]) => s.readingOrder.includes(path))) } }));
        },
        patchDoc: (path, content) => {
          if (!get().docs[path]) return;
          set((s) => ({ docs: { ...s.docs, [path]: { text: content, title: titleOf(content, basename(path)), words: countWords(content) } } }));
        },

        export: async (format, output) => {
          set({ exporting: true });
          try {
            await get().refreshOrder();
            const { sourceFolder, readingOrder, includeToc, numberChapters } = get();
            if (sourceFolder === null || readingOrder.length === 0) throw new Error("Select a canvas with Markdown files before exporting.");
            await flushPersist();
            const opts = { source: { type: "folder" as const, folder: sourceFolder }, ordering: "reading_flow" as const, include_toc: includeToc, number_chapters: numberChapters, output };
            const report = format === "markdown" ? await exportApi.markdown(opts) : await exportApi.docx(opts);
            const parts = [
              report.assets > 0 ? `${report.assets} image${report.assets === 1 ? "" : "s"} saved next to it` : null,
              report.warnings.length ? `${report.warnings.length} warning${report.warnings.length === 1 ? "" : "s"}` : null,
            ].filter(Boolean);
            toast.success(`Exported ${report.documents} file${report.documents === 1 ? "" : "s"}`, {
              description: parts.length ? parts.join(" · ") : undefined,
            });
            return report;
          } catch (e) { useNoticesStore.getState().report(e, "export"); return null; }
          finally { set({ exporting: false }); }
        },
      };
    },
    { name: "book" },
  ),
);

onBeforeProjectClose(async () => { await flushPersistFn(); });
onProjectClosed(() => {
  clearTimeout(saveTimer);
  orderRequestId += 1;
  useBookStore.setState({ sourceFolder: null, readingOrder: [], orderFolder: null, orderLoading: false, orderWarnings: [], docs: {}, loaded: false });
});
