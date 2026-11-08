import { Copy, FolderInput, ListTree, RotateCcw } from "lucide-react";
import { toast } from "sonner";
import type { CommitInfo } from "@/state";
import { ContextContent, ContextItem, ContextMenu, ContextSeparator, ContextTrigger } from "@/shared/ui/menu";
import { relativeTime } from "@/lib/time";
import { cn } from "@/lib/utils";

export const ROW_H = 84;

interface Props {
  commit: CommitInfo;
  isHead: boolean;
  selected: boolean;
  compared: boolean;
  touchesActive: boolean;
  summary: string;
  isLast: boolean;
  onClick: (e: React.MouseEvent) => void;
  onParallel: () => void;
  onRestore: () => void;
}

/** One row of the version history; merge commits are marked even while the v1 graph stays linear. */
export function CommitNode({ commit, isHead, selected, compared, touchesActive, summary, isLast, onClick, onParallel, onRestore }: Props) {
  return (
    <ContextMenu>
      <ContextTrigger asChild>
        <div style={{ height: ROW_H }} className="relative px-2" role="listitem">
          <span className={cn("absolute left-[28px] top-0 w-px bg-faint/50", isLast ? "h-[34px]" : "h-full")} />
          <button
            onClick={onClick}
            className={cn("relative flex h-[76px] w-full items-start gap-4 rounded-card pl-[14px] pr-3 pt-3 text-left transition-colors duration-150", selected || compared ? "bg-soft" : "hover:bg-hover")}
            aria-pressed={selected}
          >
            <span className="relative mt-[22px] flex h-4 w-4 shrink-0 items-center justify-center">
              {isHead ? <span className="h-4 w-4 rounded-full border-2 border-accent bg-bg"><span className="m-[2px] block h-2 w-2 rounded-full bg-accent" /></span> : <span className={cn("h-2 w-2 rounded-full", selected ? "bg-accent" : "bg-faint")} />}
              {touchesActive && <span className="absolute -left-[9px] h-1.5 w-1.5 rounded-full bg-accent" title="Touches the open file" />}
            </span>
            <span className="min-w-0 flex-1">
              <span className="block text-[11px] text-muted">{relativeTime(commit.timestamp)}</span>
              <span className={cn("mt-0.5 flex items-center gap-2 text-[13px]", selected ? "font-semibold" : "font-medium")}>
                <span className="truncate">{commit.message.split("\n")[0]}</span>
                {isHead && <span className="shrink-0 rounded-full border border-accent/40 px-1.5 text-[10px] font-medium text-accent">HEAD</span>}
                {commit.parents.length > 1 && <span className="shrink-0 rounded-full border border-border px-1.5 text-[10px] font-medium text-muted">Merge</span>}
              </span>
              <span className="mt-0.5 block truncate text-[11px] text-muted">{summary}</span>
            </span>
          </button>
        </div>
      </ContextTrigger>
      <ContextContent>
        <ContextItem onSelect={onParallel}><FolderInput size={14} /> Open as parallel folder</ContextItem>
        <ContextItem onSelect={onRestore}><RotateCcw size={14} /> Restore this version</ContextItem>
        <ContextSeparator />
        <ContextItem onSelect={() => { void navigator.clipboard.writeText(commit.message); toast.success("Message copied"); }}><Copy size={14} /> Copy message</ContextItem>
        <ContextItem onSelect={onClick as unknown as () => void}><ListTree size={14} /> View changed files</ContextItem>
      </ContextContent>
    </ContextMenu>
  );
}
