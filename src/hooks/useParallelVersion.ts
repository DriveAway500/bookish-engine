import { useCallback } from "react";
import { toast } from "sonner";
import { useEditorStore, useVersionsStore } from "@/state";
import { join } from "@/lib/paths";
import { useOpenFile } from "./useOpenFile";

/** "Open as parallel folder": read-only tab of the active (or first changed) file at that version. */
export function useParallelVersion() {
  const openFile = useOpenFile();
  return useCallback(async (commitId: string, filePath?: string) => {
    const v = useVersionsStore.getState();
    const folder = await v.openParallel(commitId);
    if (!folder) return;
    const ed = useEditorStore.getState();
    const active = ed.tabs.find((t) => t.id === ed.activeTabId && t.kind === "current")?.path;
    const path = filePath ?? active ?? v.diff?.files[0]?.path;
    const short = v.log.find((c) => c.id === commitId)?.short_id ?? commitId.slice(0, 7);
    if (!path) { toast.success(`Parallel folder ready: ${folder}`); return; }
    await openFile(join(folder, path), { kind: "parallel", hash: short, currentPath: path, label: `${path.split("/").pop()} · ${short}` });
  }, [openFile]);
}
