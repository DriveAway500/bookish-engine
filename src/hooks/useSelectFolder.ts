import { useCallback } from "react";
import { useProjectStore, useStructureStore } from "@/state";
import { isDirectChild, isHidden, isMarkdown } from "@/lib/paths";

/** Selecting a folder always flushes the previous canvas first (handled inside the store). */
export function useSelectFolder() {
  return useCallback(async (folder: string) => {
    const tree = useProjectStore.getState().tree;
    const files = tree
      .filter((e) => e.kind === "File" && isMarkdown(e.path) && !isHidden(e.path) && isDirectChild(e.path, folder))
      .map((e) => e.path);
    await useStructureStore.getState().selectFolder(folder, files);
  }, []);
}
