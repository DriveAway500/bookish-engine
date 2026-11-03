import { useCallback } from "react";
import { toast } from "sonner";
import { useConflictsStore } from "@/state";

export function useConflictResolution() {
  const conflicts = useConflictsStore((s) => s.conflicts);
  const activePath = useConflictsStore((s) => s.activePath);
  const active = conflicts.find((c) => c.path === activePath) ?? conflicts[0] ?? null;

  const keepMine = useCallback(async (path: string) => { await useConflictsStore.getState().resolveKeepMine(path); toast.success("Kept your version"); }, []);
  const keepDisk = useCallback(async (path: string) => { await useConflictsStore.getState().resolveKeepDisk(path); toast.success("Kept the version on disk"); }, []);
  const later = useCallback((path: string) => useConflictsStore.getState().dismiss(path), []);

  return { conflicts, active, setActive: useConflictsStore.getState().setActive, keepMine, keepDisk, later };
}
