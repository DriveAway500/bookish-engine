import { useCallback, useMemo } from "react";
import { useEditorStore, useProjectStore, useStructureStore, useVersionsStore } from "@/state";

/** Committing is only ever triggered from here (Rule 3): flush everything, then create the version. */
export function useCommitFlow() {
  const gitStatus = useProjectStore((s) => s.gitStatus);
  const author = useProjectStore((s) => s.author);
  const busy = useVersionsStore((s) => s.busy.commit);

  const changedFiles = useMemo(() => {
    if (!gitStatus) return [];
    return [
      ...gitStatus.modified.map((path) => ({ path, change: "modified" as const })),
      ...gitStatus.added.map((path) => ({ path, change: "added" as const })),
      ...gitStatus.untracked.map((path) => ({ path, change: "added" as const })),
      ...gitStatus.deleted.map((path) => ({ path, change: "deleted" as const })),
    ];
  }, [gitStatus]);

  const submit = useCallback(async (message: string): Promise<boolean> => {
    const a = useProjectStore.getState().author;
    if (!a || !message.trim()) return false;
    await useEditorStore.getState().flushAll();
    await useStructureStore.getState().flush();
    await useProjectStore.getState().flush();
    const info = await useVersionsStore.getState().createCommit(message.trim(), a);
    if (info) await useProjectStore.getState().refreshGitStatus().catch(() => undefined);
    return info !== null;
  }, []);

  return { author, changedFiles, busy, submit };
}
