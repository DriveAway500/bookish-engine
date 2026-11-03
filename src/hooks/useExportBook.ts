import { useCallback } from "react";
import { useBookStore, useProjectStore, type ExportFormat } from "@/state";
import { pickSavePath } from "@/platform/dialog";

export function useExportBook() {
  const exporting = useBookStore((s) => s.exporting);
  const exportBook = useCallback(async (format: ExportFormat) => {
    const ext = format === "markdown" ? "md" : "docx";
    const name = (useProjectStore.getState().info?.name ?? "manuscript").replace(/\s+/g, "-").toLowerCase();
    const output = await pickSavePath(`${name}.${ext}`, ext);
    if (!output) return null;
    return useBookStore.getState().export(format, output);
  }, []);
  return { exportBook, exporting };
}
