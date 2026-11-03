import { useMemo } from "react";
import { useProjectStore } from "@/state";

/** Paths with changes not yet folded into a version (amber dot). */
export function useUnversioned(): Set<string> {
  const g = useProjectStore((s) => s.gitStatus);
  return useMemo(() => new Set(g ? [...g.modified, ...g.added, ...g.untracked, ...g.deleted] : []), [g]);
}
