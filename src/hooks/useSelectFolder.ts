import { useCallback } from "react";
import { useProjectStore, useStructureStore } from "@/state";
import { canvasEntriesForFolder } from "@/lib/paths";

export { canvasEntriesForFolder };

/** Selecting a folder flushes the previous canvas before loading the next one. */
export function useSelectFolder() {
  return useCallback(async (folder: string) => {
    const tree = useProjectStore.getState().tree;
    await useStructureStore.getState().selectFolder(folder, canvasEntriesForFolder(tree, folder));
  }, []);
}
