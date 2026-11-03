import { useCallback } from "react";
import { useConflictsStore, useProjectStore, useVersionsStore } from "@/state";

export type SyncState = "synced" | "ahead" | "conflict";

export function useSync() {
  const unpushed = useVersionsStore((s) => s.unpushed);
  const busy = useVersionsStore((s) => s.busy);
  const hasConflicts = useConflictsStore((s) => s.conflicts.length > 0);
  const state: SyncState = hasConflicts ? "conflict" : unpushed > 0 ? "ahead" : "synced";

  const send = useCallback(() => useVersionsStore.getState().push(), []);

  const receive = useCallback(async () => {
    const report = await useVersionsStore.getState().pull();
    if (report) {
      for (const path of report.conflicts) useConflictsStore.getState().push({ path, kind: "DirtyVsExternal" });
      await Promise.allSettled([useProjectStore.getState().refreshTree(), useProjectStore.getState().refreshGitStatus()]);
    }
  }, []);

  const reload = useCallback(async () => {
    await Promise.allSettled([
      useProjectStore.getState().refreshTree(),
      useProjectStore.getState().refreshGitStatus(),
      useVersionsStore.getState().loadLog({ reset: true }),
    ]);
  }, []);

  return { state, unpushed, busy, send, receive, reload };
}
