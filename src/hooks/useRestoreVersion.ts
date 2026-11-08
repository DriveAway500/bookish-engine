import { useCallback } from "react";
import { useProjectStore, useVersionsStore } from "@/state";

/** Restores the working tree, then refreshes all frontend snapshots affected by the operation. */
export function useRestoreVersion() {
  return useCallback(async (commitId: string) => {
    const restored = await useVersionsStore.getState().restore(commitId);
    if (!restored) return;
    await Promise.allSettled([
      useProjectStore.getState().refreshTree(),
      useProjectStore.getState().refreshGitStatus(),
      useProjectStore.getState().refreshDirtySummary(),
      useVersionsStore.getState().loadLog({ reset: true }),
    ]);
  }, []);
}
