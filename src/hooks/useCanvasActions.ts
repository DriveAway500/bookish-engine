import { useCallback } from "react";
import { useProjectStore, useStructureStore } from "@/state";
import { uniqueName } from "@/lib/paths";
import { useOpenFile } from "./useOpenFile";

/** Canvas actions that also touch the file system (create file, add existing file). */
export function useCanvasActions() {
  const openFile = useOpenFile();

  /** Double-click on empty canvas: new `untitled.md`, placed at `at`, opened for renaming/writing. */
  const createPieceAt = useCallback(async (at: { x: number; y: number }) => {
    const folder = useStructureStore.getState().selectedFolder;
    if (folder === null) return;
    const taken = new Set(useProjectStore.getState().tree.map((e) => e.path));
    const path = uniqueName(folder, "untitled", ".md", taken);
    try {
      await useProjectStore.getState().createFile(path);
      useStructureStore.getState().addPiece(path, at);
      await useStructureStore.getState().loadExcerpts([path]);
      useStructureStore.getState().setSelection([path]);
      await openFile(path);
    } catch { /* reported by store */ }
  }, [openFile]);

  const addExistingPiece = useCallback(async (path: string, at: { x: number; y: number }) => {
    const s = useStructureStore.getState();
    if (s.canvas?.pieces[path]) { s.updatePiece(path, at); return; }
    s.addPiece(path, at);
    await s.loadExcerpts([path]);
  }, []);

  return { createPieceAt, addExistingPiece };
}
