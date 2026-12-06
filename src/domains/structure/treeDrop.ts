import { useSyncExternalStore } from "react";
import { dirname } from "@/lib/paths";

/** A path can be moved into `folder` unless it is already there, is the folder itself, or is an ancestor of it. */
export function canDropPathInto(source: string, isDirectory: boolean, folder: string) {
  return source !== folder
    && dirname(source) !== folder
    && !(isDirectory && folder.startsWith(`${source}/`));
}

/** Folder (project-relative path, "" = root) of the tree drop zone under a screen point, or null. */
export function treeFolderAt(x: number, y: number): string | null {
  const zone = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-tree-drop]");
  return zone ? zone.dataset.treeDrop ?? "" : null;
}

// Folder the canvas is currently dragging a piece over (the canvas uses pointer-based dnd-kit, the tree
// uses HTML5 DnD, so the two cannot share drag state; this tiny store lets the tree highlight the target).
let hover: string | null = null;
const listeners = new Set<() => void>();
export function setTreeDropHover(folder: string | null) {
  if (folder === hover) return;
  hover = folder;
  listeners.forEach((listener) => listener());
}
export const useTreeDropHover = () =>
  useSyncExternalStore(
    (listener) => { listeners.add(listener); return () => { listeners.delete(listener); }; },
    () => hover,
  );
