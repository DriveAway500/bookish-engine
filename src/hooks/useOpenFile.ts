import { useCallback } from "react";
import { toast } from "sonner";
import { useEditorStore, type OpenOptions } from "@/state";
import { isCanvasFile } from "@/lib/paths";

export const FOCUS_EDITOR_EVENT = "mosaic:focus-editor";

/** Opens Markdown pieces and images; other project files remain visible/revealable but cannot be opened here. */
export function useOpenFile() {
  return useCallback(async (path: string, opts?: OpenOptions) => {
    if (!isCanvasFile(path)) {
      toast.info("This file cannot be opened in the editor", { description: "MosaicPlus opens Markdown and image files only." });
      return null;
    }
    try {
      const id = await useEditorStore.getState().open(path, opts);
      // An asynchronous open may finish after the user has selected another tab. Do not send
      // a stale focus request to the editor in that case.
      if (useEditorStore.getState().activeTabId === id) {
        window.dispatchEvent(new CustomEvent(FOCUS_EDITOR_EVENT, { detail: id }));
      }
      return id;
    } catch {
      return null; // the store already reported the backend error
    }
  }, []);
}
