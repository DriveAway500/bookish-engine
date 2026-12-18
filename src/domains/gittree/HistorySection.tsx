import { useEffect } from "react";
import { Copy, FileDiff, Filter, FolderInput, MoreHorizontal, RotateCcw, Rows3, Rows2 } from "lucide-react";
import { toast } from "sonner";
import { selectUncommittedCount, selectVisibleLog, useEditorStore, useGitTreeStore, useProjectStore, useVersionsStore } from "@/state";
import { REF_EMPTY_TREE, REF_WORKING_TREE } from "@/backend/types";
import type { CommitInfo } from "@/backend/types";
import { useParallelVersion } from "@/hooks";
import { Button } from "@/shared/ui/button";
import { ContextContent, ContextItem, ContextMenu, ContextSeparator, ContextTrigger, Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@/shared/ui/menu";
import { Spinner } from "@/shared/ui/misc";
import { isInternalAppFile } from "@/domains/versions/fileVisibility";
import { useConfirmedRestore } from "@/domains/versions/useConfirmedRestore";
import { relativeTime } from "@/lib/time";
import { cn } from "@/lib/utils";

const copy = (text: string, label: string) => { void navigator.clipboard.writeText(text); toast.success(`${label} copied`); };

/** Commit history: selecting a commit compares it with its first parent. Ancestry is not drawn in the tree. */
export function HistoryList() {
  const log = useVersionsStore(selectVisibleLog);
  const loading = useVersionsStore((s) => s.loadingLog);
  const loadingMore = useVersionsStore((s) => s.loadingMore);
  const filterPath = useVersionsStore((s) => s.filters.path);
  const touches = useVersionsStore((s) => s.fileTouchIds);
  const unborn = useGitTreeStore((s) => s.refs?.head.unborn ?? false);
  const target = useGitTreeStore((s) => s.target);
  const base = useGitTreeStore((s) => s.base);
  const uncommitted = useProjectStore(selectUncommittedCount);
  const activePath = useEditorStore((s) => s.tabs.find((t) => t.id === s.activeTabId)?.path ?? null);
  const parallel = useParallelVersion();
  const restore = useConfirmedRestore();
  const store = useGitTreeStore.getState;

  useEffect(() => { void useVersionsStore.getState().loadFileHistory(activePath); }, [activePath]);

  const compareCommit = (c: CommitInfo) => store().setComparison({ base: c.parents[0] ?? REF_EMPTY_TREE, target: c.id, mergeBase: false });
  const openCommit = (c: CommitInfo) => useEditorStore.getState().openGitCommit(c.id, `${c.short_id} · ${c.message.split("\n")[0] ?? ""}`.slice(0, 48));
  const pending = unborn ? base === REF_EMPTY_TREE && target === REF_WORKING_TREE : base === "HEAD" && target === REF_WORKING_TREE;

  return (
    <div>
      {filterPath && !isInternalAppFile(filterPath) && (
        <div className="mb-2 flex items-center gap-2 rounded-card bg-soft px-2.5 py-1.5 text-xs">
          <Filter size={12} className="shrink-0" />
          <span className="min-w-0 flex-1 truncate font-mono" title={filterPath}>{filterPath}</span>
          <Button size="sm" variant="ghost" onClick={() => void useVersionsStore.getState().setFilters({ path: null })}>Clear</Button>
        </div>
      )}
      <ul
        aria-label="Commit history"
        className="scroll-y -mx-2 max-h-[320px]"
        onScroll={(e) => {
          const el = e.currentTarget;
          if (el.scrollHeight - el.scrollTop - el.clientHeight < 120) void useVersionsStore.getState().loadMore();
        }}
      >
        {uncommitted > 0 && (
          <li className="px-2">
            <div className={cn("flex items-center gap-1 rounded-card border border-transparent", pending ? "border-border bg-soft" : "hover:bg-hover")}>
              <button
                type="button"
                aria-pressed={pending}
                onClick={() => store().setComparison({ base: unborn ? REF_EMPTY_TREE : "HEAD", target: REF_WORKING_TREE, mergeBase: false })}
                className="min-w-0 flex-1 px-2.5 py-2 text-left"
              >
                <span className="block truncate text-[13px] font-medium">{unborn ? "Project changes pending" : "Uncommitted changes"}</span>
                <span className="block text-[11px] text-muted">{uncommitted} {uncommitted === 1 ? "file" : "files"} · not saved as a version yet</span>
              </button>
              <Button size="sm" className="mr-1.5 shrink-0" onClick={() => useVersionsStore.getState().setCreateOpen(true)}>Create version</Button>
            </div>
          </li>
        )}
        {log.length === 0 && !loading && (
          <li className="px-4 py-4 text-center text-xs text-muted">{unborn ? "No commits yet" : filterPath ? "No version touches this file." : "No versions."}</li>
        )}
        {loading && log.length === 0 && <li className="grid place-items-center py-4"><Spinner /></li>}
        {log.map((c, i) => {
          const selected = target === c.id;
          const isHead = i === 0 && !filterPath;
          const subject = c.message.split("\n")[0] || "(no message)";
          const row = (
            <div className={cn("group flex items-center gap-1 rounded-card border border-transparent", selected ? "border-border bg-soft" : "hover:bg-hover")}>
              <button type="button" aria-pressed={selected} onClick={() => compareCommit(c)} className="min-w-0 flex-1 px-2.5 py-1.5 text-left">
                <span className="flex items-center gap-1.5">
                  <span className={cn("truncate text-[13px]", selected ? "font-semibold" : "font-medium")}>{subject}</span>
                  {isHead && <span className="shrink-0 rounded-full border border-accent/40 px-1.5 text-[10px] font-medium text-accent">HEAD</span>}
                  {c.parents.length > 1 && <span className="shrink-0 rounded-full border border-border px-1.5 text-[10px] font-medium text-muted">Merge</span>}
                  {touches.includes(c.id) && <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-accent" title="Modifies the open file" />}
                </span>
                <span className="block truncate text-[11px] text-muted"><span className="font-mono">{c.short_id}</span> · {relativeTime(c.timestamp)} · {c.author.name}</span>
              </button>
              <Menu>
                <MenuTrigger asChild>
                  <button type="button" aria-label={`Actions for ${c.short_id}`} className="mr-1 shrink-0 rounded p-1 text-faint hover:bg-hover hover:text-fg data-[state=open]:bg-hover"><MoreHorizontal size={14} /></button>
                </MenuTrigger>
                <MenuContent align="end"><CommitMenu c={c} open={() => openCommit(c)} worktree={() => void parallel.openFolder(c.id)} restore={() => restore(c.id)} Item={MenuItem} Sep={MenuSeparator} /></MenuContent>
              </Menu>
            </div>
          );
          return (
            <li key={c.id} className="px-2">
              <ContextMenu>
                <ContextTrigger asChild>{row}</ContextTrigger>
                <ContextContent><CommitMenu c={c} open={() => openCommit(c)} worktree={() => void parallel.openFolder(c.id)} restore={() => restore(c.id)} Item={ContextItem} Sep={ContextSeparator} /></ContextContent>
              </ContextMenu>
            </li>
          );
        })}
        {loadingMore && <li className="grid place-items-center py-2"><Spinner /></li>}
      </ul>
    </div>
  );
}

function CommitMenu({ c, open, worktree, restore, Item, Sep }: {
  c: CommitInfo; open: () => void; worktree: () => void; restore: () => void;
  Item: React.ElementType; Sep: React.ElementType;
}) {
  const st = useGitTreeStore.getState;
  return (
    <>
      <Item onSelect={() => st().setComparison({ base: c.id })}><Rows3 size={14} /> Set as Base</Item>
      <Item onSelect={() => st().setComparison({ target: c.id })}><Rows2 size={14} /> Set as Target</Item>
      <Item onSelect={open}><FileDiff size={14} /> Open commit in editor</Item>
      <Sep />
      <Item onSelect={worktree}><FolderInput size={14} /> Open in worktree</Item>
      <Item onSelect={restore}><RotateCcw size={14} /> Restore</Item>
      <Sep />
      <Item onSelect={() => copy(c.id, "SHA")}><Copy size={14} /> Copy SHA</Item>
      <Item onSelect={() => copy(c.message, "Message")}><Copy size={14} /> Copy message</Item>
    </>
  );
}
