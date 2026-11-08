import { create } from "zustand";
import { devtools } from "zustand/middleware";
import { z } from "zod";
import { toast } from "sonner";
import { exportApi, fileApi, MosaicBackendError } from "@/backend";
import type { ExportReport } from "./types";
import { useNoticesStore } from "./notices";
import { onBeforeProjectClose, onProjectClosed } from "./lifecycle";
import { arrayMove } from "@/lib/utils";
import { basename, pathMatches } from "@/lib/paths";
import { countWords, titleOf } from "@/lib/words";

export const BOOK_FILE = "book.json";
const SAVE_MS = 400;

/** `book.json` — validated on load; unknown/invalid content falls back to an empty manuscript. */
const bookFileSchema = z.object({
  version: z.literal(1),
  readingOrder: z.array(z.string()),
  includeToc: z.boolean().default(true),
  numberChapters: z.boolean().default(true),
});

export interface BookDoc { text: string; title: string; words: number }
export type ExportFormat = "markdown" | "docx";

interface BookState {
  readingOrder: string[];
  /** Non-null only while "Order files" mode is active. */
  draftOrder: string[] | null;
  includeToc: boolean;
  numberChapters: boolean;
  readingView: boolean;
  originLabels: boolean;
  saving: boolean;
  exporting: boolean;
  loaded: boolean;
  docs: Record<string, BookDoc>;
  load: () => Promise<void>;
  enterReorder: () => void;
  exitReorder: (save: boolean) => void;
  move: (from: number, to: number) => void;
  addFile: (path: string) => void;
  removeFile: (path: string) => void;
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
/** Assigned while the store is created; lets lifecycle hooks flush a pending book.json write. */
let flushPersistFn: () => Promise<void> = async () => undefined;

export const useBookStore = create<BookState>()(
  devtools(
    (set, get) => {
      const writeNow = async () => {
        const { readingOrder, includeToc, numberChapters } = get();
        const json = JSON.stringify({ version: 1, readingOrder, includeToc, numberChapters }, null, 2);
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

      return {
        readingOrder: [], draftOrder: null, includeToc: true, numberChapters: true,
        readingView: false, originLabels: true, saving: false, exporting: false, loaded: false, docs: {},

        load: async () => {
          let raw: string;
          try {
            raw = await fileApi.read(BOOK_FILE);
          } catch (error) {
            if (error instanceof MosaicBackendError && error.code === "NOT_FOUND") {
              set({ readingOrder: [], draftOrder: null, docs: {}, includeToc: true, numberChapters: true, loaded: true });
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
            toast.warning("book.json is not valid; starting with an empty reading order.");
            set({ readingOrder: [], draftOrder: null, docs: {}, includeToc: true, numberChapters: true, loaded: true });
            return;
          }

          const parsed = bookFileSchema.safeParse(value);
          if (!parsed.success) {
            toast.warning("book.json is not valid; starting with an empty reading order.");
            set({ readingOrder: [], draftOrder: null, docs: {}, includeToc: true, numberChapters: true, loaded: true });
            return;
          }

          set({
            readingOrder: parsed.data.readingOrder,
            draftOrder: null,
            includeToc: parsed.data.includeToc,
            numberChapters: parsed.data.numberChapters,
            docs: {},
            loaded: true,
          });
          await get().loadDocs(parsed.data.readingOrder);
        },

        enterReorder: () => set((s) => ({ draftOrder: [...s.readingOrder] })),
        exitReorder: (save) => {
          const draft = get().draftOrder;
          if (save && draft) { set({ readingOrder: draft, draftOrder: null }); persist(); }
          else set({ draftOrder: null });
        },
        move: (from, to) => {
          const { draftOrder, readingOrder } = get();
          if (draftOrder) set({ draftOrder: arrayMove(draftOrder, from, to) });
          else { set({ readingOrder: arrayMove(readingOrder, from, to) }); persist(); }
        },
        addFile: (path) => {
          if (get().readingOrder.includes(path)) return;
          set((s) => ({ readingOrder: [...s.readingOrder, path] }));
          persist();
          void get().loadDocs([path]);
        },
        removeFile: (path) => { set((s) => ({ readingOrder: s.readingOrder.filter((p) => p !== path) })); persist(); },
        renamePaths: (from, to) => {
          const remap = (path: string) => pathMatches(path, from) ? `${to}${path.slice(from.length)}` : path;
          set((s) => {
            const docs: Record<string, BookDoc> = {};
            for (const [path, doc] of Object.entries(s.docs)) docs[remap(path)] = doc;
            return {
              readingOrder: s.readingOrder.map(remap),
              draftOrder: s.draftOrder?.map(remap) ?? null,
              docs,
            };
          });
          persist();
        },
        removePaths: (path) => {
          const before = get().readingOrder;
          const readingOrder = before.filter((entry) => !pathMatches(entry, path));
          set((s) => ({
            readingOrder,
            draftOrder: s.draftOrder?.filter((entry) => !pathMatches(entry, path)) ?? null,
            docs: Object.fromEntries(Object.entries(s.docs).filter(([entry]) => !pathMatches(entry, path))),
          }));
          if (readingOrder.length !== before.length) persist();
        },
        setOptions: (patch) => { set(patch); persist(); },
        toggleReadingView: () => set((s) => ({ readingView: !s.readingView })),
        toggleOriginLabels: () => set((s) => ({ originLabels: !s.originLabels })),

        loadDocs: async (paths) => {
          const missing = paths.filter((p) => !get().docs[p]);
          const res = await Promise.allSettled(missing.map((p) => fileApi.read(p)));
          const next: Record<string, BookDoc> = {};
          res.forEach((r, i) => {
            if (r.status === "fulfilled") next[missing[i]] = { text: r.value, title: titleOf(r.value, basename(missing[i])), words: countWords(r.value) };
          });
          set((s) => ({ docs: { ...s.docs, ...next } }));
        },
        patchDoc: (path, content) => {
          if (!get().docs[path]) return;
          set((s) => ({ docs: { ...s.docs, [path]: { text: content, title: titleOf(content, basename(path)), words: countWords(content) } } }));
        },

        export: async (format, output) => {
          const { readingOrder, includeToc, numberChapters } = get();
          set({ exporting: true });
          try {
            await flushPersist();
            const opts = { source: { type: "explicit_order" as const, paths: readingOrder }, include_toc: includeToc, number_chapters: numberChapters, output };
            const report = format === "markdown" ? await exportApi.markdown(opts) : await exportApi.docx(opts);
            toast.success(`Exported ${report.documents} file${report.documents === 1 ? "" : "s"}`, {
              description: report.warnings.length ? `${report.warnings.length} warning${report.warnings.length === 1 ? "" : "s"}` : undefined,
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
  useBookStore.setState({ readingOrder: [], draftOrder: null, docs: {}, loaded: false });
});
