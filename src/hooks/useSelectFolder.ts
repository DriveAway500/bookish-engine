import { useCallback } from "react";
import { useProjectStore, useStructureStore } from "@/state";
import { isDirectChild, isHidden, isMarkdown } from "@/lib/paths";
import type { DirEntryDto } from "@/state";

/** Returns Markdown files and directories that contain at least one Markdown document. */
export function canvasEntriesForFolder(tree: DirEntryDto[], folder: string): string[] {
  const files = tree
    .filter((entry) => entry.kind === "File" && isMarkdown(entry.path) && !isHidden(entry.path))
    .map((entry) => entry.path);
  const fileSet = new Set(files);
  const directories = new Set(tree
    .filter((entry) => entry.kind === "Dir" && !isHidden(entry.path))
    .filter((entry) => files.some((path) => path.startsWith(`${entry.path}/`)))
    .map((entry) => entry.path));

  return tree
    .filter((entry) => isDirectChild(entry.path, folder))
    .filter((entry) => entry.kind === "File" ? fileSet.has(entry.path) : directories.has(entry.path))
    .map((entry) => entry.path);
}

/** Selecting a folder flushes the previous canvas before loading the next one. */
export function useSelectFolder() {
  return useCallback(async (folder: string) => {
    const tree = useProjectStore.getState().tree;
    await useStructureStore.getState().selectFolder(folder, canvasEntriesForFolder(tree, folder));
  }, []);
}
