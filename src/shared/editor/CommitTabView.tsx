import { useEffect } from "react";
import { useVersionsStore, type Tab } from "@/state";
import { CommitDetail } from "@/domains/versions/CommitDetail";

/** Commit details (message, files, diff, restore) inside the editor. */
export function CommitTabView({ tab }: { tab: Tab }) {
  const id = tab.git?.commitId ?? null;
  useEffect(() => { if (id) void useVersionsStore.getState().selectCommit(id); }, [id]);
  return <div className="min-h-0 flex-1"><CommitDetail /></div>;
}
