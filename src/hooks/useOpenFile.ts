import { useCallback } from "react";
import { useEditorStore, type OpenOptions } from "@/state";

export const FOCUS_EDITOR_EVENT = "mosaic:focus-editor";

/**
 * Rule 1 — universal file-click contract.
 * Activates/opens the tab, shows the editor panel and asks CodeMirror to take focus.
 */
export function useOpenFile() {
  return useCallback(async (path: string, opts?: OpenOptions) => {
    try {
      const id = await useEditorStore.getState().open(path, opts);
      window.dispatchEvent(new CustomEvent(FOCUS_EDITOR_EVENT, { detail: id }));
      return id;
    } catch {
      return null; // already reported by the store
    }
  }, []);
}
