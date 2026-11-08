import { useCallback } from "react";
import { projectApi } from "@/backend";
import { isDirectChild, isHidden, isMarkdown } from "@/lib/paths";
import { useBookStore, useConflictsStore, useEditorStore, useNoticesStore, useProjectStore, useStructureStore, useVersionsStore } from "@/state";

export type SyncState = "synced" | "ahead" | "behind" | "diverged" | "conflict" | "no-remote";

export function useSync() {
  const gitStatus = useProjectStore((s) => s.gitStatus);
  const busy = useVersionsStore((s) => s.busy);
  const hasConflicts = useConflictsStore((s) => s.conflicts.length > 0);
  const ahead = gitStatus?.ahead ?? 0;
  const behind = gitStatus?.behind ?? 0;
  const upstream = gitStatus?.upstream ?? null;

  const state: SyncState = hasConflicts ? "conflict"
    : gitStatus && !upstream ? "no-remote"
    : ahead > 0 && behind > 0 ? "diverged"
    : ahead > 0 ? "ahead"
    : behind > 0 ? "behind"
    : "synced";

  const label = !gitStatus ? "Checking sync"
    : !upstream ? "No remote configured"
    : ahead > 0 && behind > 0 ? `${ahead} ahead · ${behind} behind`
    : ahead > 0 ? `${ahead} ahead`
    : behind > 0 ? `${behind} behind`
    : "Synchronized";

  const send = useCallback(async () => {
    await useVersionsStore.getState().push();
    await useProjectStore.getState().refreshGitStatus().catch(() => undefined);
  }, []);

  const receive = useCallback(async () => {
    const report = await useVersionsStore.getState().pull();
    if (report) {
      await Promise.allSettled([
        useProjectStore.getState().refreshTree(),
        useProjectStore.getState().refreshGitStatus(),
        useProjectStore.getState().refreshDirtySummary(),
      ]);
      if (report.updated) await useVersionsStore.getState().loadLog({ reset: true });
    }
  }, []);

  const reload = useCallback(async () => {
    try { await projectApi.reconcile(); }
    catch (error) { useNoticesStore.getState().report(error, "reconcile"); }

    await Promise.allSettled([
      useProjectStore.getState().refreshTree(),
      useProjectStore.getState().refreshGitStatus(),
      useProjectStore.getState().refreshDirtySummary(),
      useVersionsStore.getState().loadLog({ reset: true }),
    ]);

    const project = useProjectStore.getState();
    const editor = useEditorStore.getState();
    const structure = useStructureStore.getState();
    const book = useBookStore.getState();
    const cleanTabs = editor.tabs.filter((tab) => tab.kind === "current" && editor.saveState[tab.id] === "clean");
    const tasks: Promise<unknown>[] = cleanTabs.map((tab) => {
      const exists = project.tree.some((entry) => entry.kind === "File" && entry.path === tab.path);
      if (!exists) { editor.discardPaths(tab.path); return Promise.resolve(); }
      return editor.reloadFromDisk(tab.path);
    });
    if (structure.selectedFolder !== null && structure.selectedFolder !== "" && !structure.canvasDirty) {
      const folder = structure.selectedFolder;
      const files = project.tree.filter((entry) => entry.kind === "File" && isMarkdown(entry.path) && !isHidden(entry.path) && isDirectChild(entry.path, folder)).map((entry) => entry.path);
      tasks.push(structure.selectFolder(folder, files));
    }
    if (book.draftOrder === null) tasks.push(book.load());
    const results = await Promise.allSettled(tasks);
    const rejected = results.find((result) => result.status === "rejected");
    if (rejected?.status === "rejected") useNoticesStore.getState().report(rejected.reason, "reconcile-refresh");
  }, []);

  return { state, label, ahead, behind, upstream, busy, send, receive, reload };
}
