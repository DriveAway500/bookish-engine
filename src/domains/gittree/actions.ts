import { toast } from "sonner";
import { useEditorStore, useGitTreeStore } from "@/state";
import type { GNode } from "./model";

/** Opens the diff of a changed path in the editor, for the comparison on screen. */
export function openDiff(path: string): boolean {
  const request = useGitTreeStore.getState().dataRequest;
  if (!request) return false;
  useEditorStore.getState().openGitDiff({ path, request });
  return true;
}

/** The path whose diff a node stands for: itself, or the new path of a rename source. */
export function diffPathOf(node: GNode): string | null {
  if (node.renameTo) return node.renameTo;
  if (node.kind === "file" && node.change) return node.path;
  if (node.kind === "dir" && node.replacement?.fileChange) return node.path;
  return null;
}

export function openNodeDiff(node: GNode): boolean {
  const path = diffPathOf(node);
  if (!path) {
    toast.info("Directories have no diff", { description: "Select a changed file to open its diff." });
    return false;
  }
  return openDiff(path);
}
