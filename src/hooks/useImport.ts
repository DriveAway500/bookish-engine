import { useCallback } from "react";
import { toast } from "sonner";
import { assetApi } from "@/backend";
import type { ImportReport } from "@/backend/types";
import { DEFAULT_PIECE, useNoticesStore, useProjectStore, useStructureStore } from "@/state";
import { pickFiles } from "@/platform/dialog";
import { isImage } from "@/lib/paths";

const IMAGE_EXTENSIONS = ["png", "jpg", "jpeg", "webp", "gif"];
const MARKDOWN_EXTENSIONS = ["md", "markdown"];
const isMarkdownSource = (p: string) => /\.(md|markdown)$/i.test(p);
const COLUMN = DEFAULT_PIECE.w + 48;
const ROW = DEFAULT_PIECE.h + 32;

/** Free grid positions for `count` new pieces: from `at` when dropped, otherwise below everything on the canvas. */
function slots(count: number, at?: { x: number; y: number }) {
  const canvas = useStructureStore.getState().canvas;
  const bottom = Object.values(canvas?.pieces ?? {}).reduce((m, l) => Math.max(m, l.y + (l.collapsed ? 38 : l.h)), 0);
  const origin = at ?? { x: 48, y: bottom > 0 ? bottom + 48 : 48 };
  return Array.from({ length: count }, (_, i) => ({ x: origin.x + (i % 3) * COLUMN, y: origin.y + Math.floor(i / 3) * ROW }));
}

function summarize(report: ImportReport, what: "image" | "document") {
  const items = report.imported.filter((f) => f.kind !== "asset").length;
  const assets = report.imported.length - items;
  if (items > 0) {
    const bits = [
      assets > 0 ? `${assets} referenced image${assets === 1 ? "" : "s"} copied alongside` : null,
      report.rewritten_references > 0 ? `${report.rewritten_references} image reference${report.rewritten_references === 1 ? "" : "s"} updated to the imported copies` : null,
    ].filter(Boolean);
    toast.success(`Imported ${items} ${what}${items === 1 ? "" : "s"}`, { description: bits.join(" · ") || undefined });
  }
  if (report.unresolved.length > 0) {
    const first = report.unresolved[0]!;
    toast.warning(`${report.unresolved.length} image reference${report.unresolved.length === 1 ? "" : "s"} could not be found`, {
      description: `${first.reference} (in ${first.document.split("/").pop()}) was left as written.`,
    });
  }
  for (const skip of report.skipped.slice(0, 3)) {
    toast.error(`Not imported: ${skip.source.split(/[\\/]/).pop()}`, { description: skip.reason });
  }
  if (report.skipped.length > 3) toast.error(`${report.skipped.length - 3} more files were not imported`);
}

/**
 * Importing files from outside the project into the folder shown on the canvas. The backend copies them
 * into the project (never leaving a reference to an outside path); this adds them to the canvas. Images a
 * Markdown document refers to are added as ignored items: they stay available but the document already
 * shows them, so they are not placed a second time.
 */
export function useImport() {
  const run = useCallback(async (kind: "images" | "markdown", sources: string[], at?: { x: number; y: number }) => {
    const folder = useStructureStore.getState().selectedFolder;
    if (folder === null || sources.length === 0) return;
    let report: ImportReport;
    try {
      report = await (kind === "images" ? assetApi.importImages(folder, sources) : assetApi.importMarkdown(folder, sources));
    } catch (error) {
      useNoticesStore.getState().report(error, "import");
      return;
    }
    // The tree must know the new files before they are placed, or the canvas would prune them as missing.
    await useProjectStore.getState().refreshTree();
    const s = useStructureStore.getState();
    const main = report.imported.filter((f) => f.kind !== "asset");
    const assets = report.imported.filter((f) => f.kind === "asset");
    const positions = slots(main.length + assets.length, at);
    main.forEach((f, i) => s.addPiece(f.path, positions[i]));
    assets.forEach((f, i) => s.addPiece(f.path, positions[main.length + i], { ignored: true }));
    await s.loadExcerpts(main.map((f) => f.path));
    if (main.length > 0) s.setSelection(main.map((f) => f.path));
    summarize(report, kind === "images" ? "image" : "document");
  }, []);

  const importImages = useCallback(async () => run("images", await pickFiles("Import images", "Images", IMAGE_EXTENSIONS)), [run]);
  const importMarkdown = useCallback(async () => run("markdown", await pickFiles("Import Markdown", "Markdown", MARKDOWN_EXTENSIONS)), [run]);

  /** Files dropped from the OS: images and Markdown are imported, anything else is reported. */
  const importDropped = useCallback(async (paths: string[], at?: { x: number; y: number }) => {
    const images = paths.filter(isImage);
    const documents = paths.filter(isMarkdownSource);
    const other = paths.filter((p) => !isImage(p) && !isMarkdownSource(p));
    if (other.length > 0) toast.error(`${other.length} dropped file${other.length === 1 ? " is" : "s are"} not an image or Markdown file`, { description: other.slice(0, 3).map((p) => p.split(/[\\/]/).pop()).join(", ") });
    if (images.length > 0) await run("images", images, at);
    if (documents.length > 0) await run("markdown", documents, images.length > 0 ? undefined : at);
  }, [run]);

  /** One chooser for both kinds: chaining the two pickers opened the file browser twice. */
  const importFiles = useCallback(
    async () => importDropped(await pickFiles("Import files", "Images and Markdown", [...IMAGE_EXTENSIONS, ...MARKDOWN_EXTENSIONS])),
    [importDropped],
  );

  return { importImages, importMarkdown, importFiles, importDropped };
}
