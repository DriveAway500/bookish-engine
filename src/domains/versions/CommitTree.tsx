import { useEffect, useMemo, useRef, useState } from "react";
import { Filter, GitBranch } from "lucide-react";
import { selectVisibleLog, useEditorStore, useProjectStore, useVersionsStore, selectUncommittedCount } from "@/state";
import { useParallelVersion } from "@/hooks";
import { Spinner } from "@/shared/ui/misc";
import { Button } from "@/shared/ui/button";
import { CommitNode, ROW_H } from "./CommitNode";
import { useConfirmedRestore } from "./useConfirmedRestore";
import { isInternalAppFile } from "./fileVisibility";

const GHOST_H = ROW_H;
const OVERSCAN = 6;

export function CommitTree() {
  const log = useVersionsStore(selectVisibleLog);
  const fullLog = useVersionsStore((s) => s.log);
  const selectedId = useVersionsStore((s) => s.selectedId);
  const compareId = useVersionsStore((s) => s.compareId);
  const touch = useVersionsStore((s) => s.fileTouchIds);
  const filterPath = useVersionsStore((s) => s.filters.path);
  const loading = useVersionsStore((s) => s.loadingLog);
  const loadingMore = useVersionsStore((s) => s.loadingMore);
  const branch = useProjectStore((s) => s.info?.branch ?? s.gitStatus?.branch ?? "main");
  const uncommitted = useProjectStore(selectUncommittedCount);
  const activePath = useEditorStore((s) => s.tabs.find((tab) => tab.id === s.activeTabId)?.path ?? null);
  const parallel = useParallelVersion();
  const restore = useConfirmedRestore();
  const box = useRef<HTMLDivElement>(null);
  const [scroll, setScroll] = useState(0);
  const [height, setHeight] = useState(600);

  useEffect(() => { void useVersionsStore.getState().loadFileHistory(activePath); }, [activePath]);
  useEffect(() => {
    const element = box.current;
    if (!element) return;
    const observer = new ResizeObserver(() => setHeight(element.clientHeight));
    observer.observe(element);
    setHeight(element.clientHeight);
    return () => observer.disconnect();
  }, []);

  const range = useMemo(() => {
    const start = Math.max(0, Math.floor((scroll - GHOST_H) / ROW_H) - OVERSCAN);
    const end = Math.min(log.length, Math.ceil((scroll + height) / ROW_H) + OVERSCAN);
    return [start, end] as const;
  }, [scroll, height, log.length]);

  const onScroll = (event: React.UIEvent<HTMLDivElement>) => {
    const element = event.currentTarget;
    setScroll(element.scrollTop);
    if (element.scrollHeight - element.scrollTop - element.clientHeight < 400) {
      void useVersionsStore.getState().loadMore();
    }
  };

  const toggleCompare = (id: string) => {
    void useVersionsStore.getState().setCompare(compareId === id ? null : id);
  };

  return (
    <section className="flex h-full min-w-0 flex-col bg-bg" aria-label="Commit history">
      <div className="flex h-12 shrink-0 items-center justify-between px-5">
        <h2 className="text-[13px] font-semibold">History</h2>
        <span className="flex items-center gap-1 text-xs text-muted"><GitBranch size={13} /> {branch}</span>
      </div>
      {filterPath && !isInternalAppFile(filterPath) && (
        <div className="mx-4 mb-2 flex items-center gap-2 rounded-card bg-soft px-3 py-1.5 text-xs">
          <Filter size={12} />
          <span className="truncate font-mono">{filterPath}</span>
          <Button
            size="sm"
            variant="ghost"
            className="ml-auto h-6"
            onClick={() => void useVersionsStore.getState().setFilters({ path: null })}
          >
            Clear
          </Button>
        </div>
      )}
      <div ref={box} onScroll={onScroll} className="scroll-y relative min-h-0 flex-1">
        <div style={{ height: GHOST_H + log.length * ROW_H }} className="relative">
          <div style={{ height: GHOST_H }} className="relative px-2">
            <span className="absolute left-[28px] top-[34px] h-full w-px bg-faint/50" />
            <button
              onClick={() => useVersionsStore.getState().setCreateOpen(true)}
              className="relative flex w-full items-start gap-4 rounded-card pl-[14px] pr-3 pt-3 text-left hover:bg-hover"
            >
              <span className="mt-[22px] h-4 w-4 shrink-0 rounded-full border-[1.5px] border-dashed border-amber bg-bg" />
              <span className="mt-1 min-w-0">
                <span className="block text-[13px] font-medium">Uncommitted changes</span>
                <span className="block text-[11px] text-muted">
                  {uncommitted === 0 ? "Working tree clean" : "Project changes pending"}
                </span>
              </span>
            </button>
          </div>
          <div
            style={{ position: "absolute", top: GHOST_H + range[0] * ROW_H, left: 0, right: 0 }}
            role="list"
          >
            {log.slice(range[0], range[1]).map((commit, offset) => {
              const index = range[0] + offset;
              return (
                <CommitNode
                  key={commit.id}
                  commit={commit}
                  isHead={fullLog[0]?.id === commit.id}
                  selected={selectedId === commit.id}
                  compared={compareId === commit.id}
                  touchesActive={touch.includes(commit.id)}
                  isLast={index === log.length - 1}
                  onClick={(event) => {
                    if (event.metaKey || event.ctrlKey) toggleCompare(commit.id);
                    else void useVersionsStore.getState().selectCommit(commit.id);
                  }}
                  onCompare={() => toggleCompare(commit.id)}
                  onWorktree={() => void parallel.openFolder(commit.id)}
                  onRestore={() => restore(commit.id)}
                />
              );
            })}
          </div>
        </div>
        {(loading || loadingMore) && <div className="flex justify-center py-3"><Spinner /></div>}
        {!loading && log.length === 0 && <p className="px-5 py-4 text-xs text-muted">No commits yet</p>}
      </div>
    </section>
  );
}
