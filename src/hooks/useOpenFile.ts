import { useCallback } from "react";
import { toast } from "sonner";
import { useEditorStore, type OpenOptions } from "@/state";
import { isMarkdown } from "@/lib/paths";

export const FOCUS_EDITOR_EVENT = "mosaic:focus-editor";

/** Opens Markdown pieces only; other project files remain visible/revealable but are not editable here. */
export function useOpenFile() {
  return useCallback(async (path: string, opts?: OpenOptions) => {
    if (!isMarkdown(path)) {
      toast.info("This file cannot be opened in the editor", { description: "MosaicPlus edits Markdown files only." });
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
