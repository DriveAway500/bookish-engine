import { useEffect, useMemo, useRef, useState } from "react";
import { Filter, GitBranch } from "lucide-react";
import { selectVisibleLog, useEditorStore, useProjectStore, useVersionsStore, selectUncommittedCount } from "@/state";
import { useParallelVersion, useRestoreVersion } from "@/hooks";
import { Spinner } from "@/shared/ui/misc";
import { Button } from "@/shared/ui/button";
import { cn } from "@/lib/utils";
import { CommitNode, ROW_H } from "./CommitNode";

const GHOST_H = 84;
const OVERSCAN = 6;

export function CommitTree() {
  const log = useVersionsStore(selectVisibleLog);
  const fullLog = useVersionsStore((s) => s.log);
  const selectedId = useVersionsStore((s) => s.selectedId);
  const compareId = useVersionsStore((s) => s.compareId);
  const stats = useVersionsStore((s) => s.stats);
  const touch = useVersionsStore((s) => s.fileTouchIds);
  const filterPath = useVersionsStore((s) => s.filters.path);
  const loading = useVersionsStore((s) => s.loadingLog);
  const loadingMore = useVersionsStore((s) => s.loadingMore);
  const branch = useProjectStore((s) => s.info?.branch ?? s.gitStatus?.branch ?? "main");
  const uncommitted = useProjectStore(selectUncommittedCount);
  const activePath = useEditorStore((s) => s.tabs.find((t) => t.id === s.activeTabId)?.path ?? null);
  const parallel = useParallelVersion();
  const restoreVersion = useRestoreVersion();
  const box = useRef<HTMLDivElement>(null);
  const [scroll, setScroll] = useState(0);
  const [height, setHeight] = useState(600);

  useEffect(() => { void useVersionsStore.getState().loadFileHistory(activePath); }, [activePath]);
  useEffect(() => {
    const el = box.current; if (!el) return;
    const ro = new ResizeObserver(() => setHeight(el.clientHeight)); ro.observe(el); setHeight(el.clientHeight);
    return () => ro.disconnect();
  }, []);

  const range = useMemo(() => {
    const start = Math.max(0, Math.floor((scroll - GHOST_H) / ROW_H) - OVERSCAN);
    const end = Math.min(log.length, Math.ceil((scroll + height) / ROW_H) + OVERSCAN);
    return [start, end] as const;
  }, [scroll, height, log.length]);

  const onScroll = (e: React.UIEvent<HTMLDivElement>) => {
    const t = e.currentTarget;
    setScroll(t.scrollTop);
    if (t.scrollHeight - t.scrollTop - t.clientHeight < 400) void useVersionsStore.getState().loadMore();
  };

  const summaryOf = (id: string, idx: number) => {
    const s = stats[id];
    if (idx === fullLog.length - 1 && !useVersionsStore.getState().hasMore) return "Project created";
    return s ? `${s.files} file${s.files === 1 ? "" : "s"} · +${s.added} −${s.removed} words` : "…";
  };

  return (
    <section className="flex h-full min-w-0 flex-col bg-bg" aria-label="Version history">
      <div className="flex h-12 shrink-0 items-center justify-between px-5">
        <h2 className="text-[13px] font-semibold">Version history</h2>
        <span className="flex items-center gap-1 text-xs text-muted"><GitBranch size={13} /> {branch ?? "main"}</span>
      </div>
      {filterPath && (
        <div className="mx-4 mb-2 flex items-center gap-2 rounded-card bg-soft px-3 py-1.5 text-xs">
          <Filter size={12} /> <span className="truncate font-mono">{filterPath}</span>
          <Button size="sm" variant="ghost" className="ml-auto h-6" onClick={() => void useVersionsStore.getState().setFilters({ path: null })}>Clear</Button>
        </div>
      )}
      <div ref={box} onScroll={onScroll} className="scroll-y relative min-h-0 flex-1">
        <div style={{ height: GHOST_H + log.length * ROW_H }} className="relative">
          <div style={{ height: GHOST_H }} className="relative px-2">
            <span className="absolute left-[28px] top-[34px] h-full w-px bg-faint/50" />
            <button onClick={() => useVersionsStore.getState().setCreateOpen(true)} className="relative flex w-full items-start gap-4 rounded-card pl-[14px] pr-3 pt-3 text-left hover:bg-hover">
              <span className="mt-[22px] h-4 w-4 shrink-0 rounded-full border-[1.5px] border-dashed border-amber bg-bg" />
              <span className="mt-1 min-w-0">
                <span className="block text-[13px] font-medium">Unversioned changes</span>
                <span className="block text-[11px] text-muted">{uncommitted === 0 ? "Nothing to fold into a version" : `${uncommitted} file${uncommitted === 1 ? "" : "s"} · working folder`}</span>
              </span>
            </button>
          </div>
          <div style={{ position: "absolute", top: GHOST_H + range[0] * ROW_H, left: 0, right: 0 }} role="list">
            {log.slice(range[0], range[1]).map((c, k) => {
              const idx = range[0] + k;
              return (
                <CommitNode
                  key={c.id} commit={c} isHead={fullLog[0]?.id === c.id} selected={selectedId === c.id} compared={compareId === c.id}
                  touchesActive={touch.includes(c.id)} summary={summaryOf(c.id, idx)} isLast={idx === log.length - 1}
                  onClick={(e) => { const v = useVersionsStore.getState(); if (e.metaKey || e.ctrlKey) void v.setCompare(compareId === c.id ? null : c.id); else void v.selectCommit(c.id); }}
                  onParallel={() => void parallel.openFolder(c.id)}
                  onRestore={() => { if (window.confirm("Your working folder will match this version. Nothing is committed and HEAD does not move. A safety snapshot of your current work is saved. Create a new version to keep it.")) void restoreVersion(c.id); }}
                />
              );
            })}
          </div>
        </div>
        {(loading || loadingMore) && <div className="flex justify-center py-3"><Spinner /></div>}
        {!loading && log.length === 0 && <p className={cn("px-5 py-4 text-xs text-muted")}>Project created · just now</p>}
      </div>
    </section>
  );
}
