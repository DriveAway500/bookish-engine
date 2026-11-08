import { useCallback } from "react";
import { gitApi, MosaicBackendError } from "@/backend";
import { toast } from "sonner";
import { FOCUS_EDITOR_EVENT } from "./useOpenFile";
import { tabIdOf, useEditorStore, useVersionsStore } from "@/state";
import { revealPath } from "@/platform/opener";
import { isMarkdown } from "@/lib/paths";

/** Opens a historical sibling checkout or a read-only file tab backed by the Git object database. */
export function useParallelVersion() {
  const openFolder = useCallback(async (commitId: string) => {
    const folder = await useVersionsStore.getState().openParallel(commitId);
    if (!folder) return null;
    try {
      await revealPath(folder);
      toast.success("Parallel folder ready", { description: folder });
      return folder;
    } catch (error) {
      toast.error("Parallel folder created, but could not reveal it", { description: `${folder} · ${error instanceof Error ? error.message : String(error)}` });
      return folder;
    }
  }, []);

  const openFileAtVersion = useCallback(async (commitId: string, path: string) => {
    if (!path || !isMarkdown(path)) {
      toast.info("Only Markdown files can be opened in the editor", { description: path || undefined });
      return null;
    }
    const commit = useVersionsStore.getState().log.find((item) => item.id === commitId);
    const short = commit?.short_id ?? commitId.slice(0, 7);
    try {
      const content = await gitApi.fileAt(commitId, path);
      const existingId = tabIdOf("parallel", path);
      if (useEditorStore.getState().tabs.some((tab) => tab.id === existingId)) {
        await useEditorStore.getState().close(existingId);
      }
      const id = await useEditorStore.getState().open(path, {
        kind: "parallel",
        readOnly: true,
        hash: short,
        currentPath: path,
        label: `${path.split("/").pop()} · ${short}`,
        content,
      });
      window.dispatchEvent(new CustomEvent(FOCUS_EDITOR_EVENT, { detail: id }));
      return id;
    } catch (error) {
      if (error instanceof MosaicBackendError && error.code === "NOT_FOUND") {
        toast.info("This file did not exist in that version", { description: path });
      } else if (error instanceof MosaicBackendError && error.code === "UNSUPPORTED") {
        toast.info("This file is binary in that version", { description: path });
      } else {
        toast.error("Could not open the historical file", { description: error instanceof Error ? error.message : String(error) });
      }
      return null;
    }
  }, []);

  return { openFolder, openFileAtVersion };
}
