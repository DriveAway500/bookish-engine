import { memo } from "react";
import { ChevronRight, Check, FileText, Folder, FolderX, Image as ImageIcon, Link2, MoreHorizontal, Package, ArrowRightLeft } from "lucide-react";
import type { ChangeStatus } from "@/backend/types";
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@/shared/ui/menu";
import { isImage } from "@/lib/paths";
import { cn } from "@/lib/utils";
import { minTextWorldSize, type Lod } from "./camera";
import { H, W } from "./layout";
import type { GNode } from "./model";
import { AreaMarks, CountChips, LineStats, StatusGlyph, copyText } from "./parts";
import { areaText, KIND_LABEL, middleEllipsis, mostSevere, STATUS } from "./statuses";

export interface NodeHandlers {
  select: (path: string) => void;
  toggle: (path: string) => void;
  open: (node: GNode) => void;
  center: (path: string) => void;
  setViewed: (node: GNode, viewed: boolean) => void;
  hover: (path: string | null) => void;
}

export interface NodeProps {
  node: GNode;
  x: number;
  y: number;
  /** Position among the visible nodes (stable id for aria-activedescendant). */
  index: number;
  lod: Lod;
  zoom: number;
  selected: boolean;
  focused: boolean;
  matched: boolean;
  viewed: boolean;
  expanded: boolean;
  hasKids: boolean;
  /** Rename relations whose other end is hidden inside this (collapsed) directory. */
  hiddenRelations: number;
  handlers: NodeHandlers;
}

/** The status a node shows: its own change, or for a directory the most severe one below it. */
function primaryStatus(node: GNode): ChangeStatus | null {
  if (node.change) return node.change.status;
  if (node.renameTo) return null;
  if (node.replacement?.fileChange) return node.replacement.fileChange.status;
  return node.kind === "dir" ? mostSevere(node.counts) : null;
}

function describeNode(node: GNode, expanded: boolean): string {
  const type = node.kind === "dir" ? (node.replacement ? "replaced path" : "directory") : KIND_LABEL[node.objectKind].toLowerCase();
  const own = node.change ? STATUS[node.change.status].label : node.renameTo ? "renamed away" : null;
  const parts = [node.path || node.name, type];
  if (own) parts.push(own);
  if (node.kind === "dir" && node.changed > 0) parts.push(`${node.changed} changed`);
  if (node.change && (node.change.staged || node.change.unstaged)) parts.push(areaText(node.change));
  if (node.kind === "dir") parts.push(expanded ? "expanded" : "collapsed");
  return parts.join(", ");
}

function TypeIcon({ node }: { node: GNode }) {
  const cls = "shrink-0 text-muted";
  if (node.replacement) return <ArrowRightLeft size={14} className={cls} aria-label="File and directory replaced each other" />;
  if (node.kind === "dir") return node.ghost ? <FolderX size={14} className={cls} /> : <Folder size={14} className={cls} />;
  if (node.objectKind === "symlink") return <Link2 size={14} className={cls} aria-label="Symlink" />;
  if (node.objectKind === "submodule") return <Package size={14} className={cls} aria-label="Submodule" />;
  if (isImage(node.path)) return <ImageIcon size={14} className={cls} />;
  return <FileText size={14} className={cls} />;
}

function subline(node: GNode): string | null {
  const c = node.change;
  if (node.renameTo) return `to: ${node.renameTo}`;
  if (c?.old_path) return `from: ${c.old_path}${c.similarity !== null ? ` · ${c.similarity}%` : ""}`;
  if (node.replacement) return node.replacement.from === "file" ? "file → directory" : "directory → file";
  if (c?.status === "type_changed") return `${c.old_kind ?? "?"} → ${c.new_kind ?? "?"}`;
  if (node.objectKind === "symlink" && c?.new_target) return `→ ${c.new_target}`;
  if (c?.binary) return "binary";
  if (c?.status === "no_net_change") return "no net change";
  if (c?.mode_changed) return "mode changed";
  return null;
}

function NodeCard({ node, x, y, index, lod, zoom, selected, focused, matched, viewed, expanded, hasKids, hiddenRelations, handlers }: NodeProps) {
  const status = primaryStatus(node);
  const meta = status ? STATUS[status] : null;
  const isRoot = node.path === "";
  const strike = node.change?.status === "deleted" || (node.ghost && !node.renameTo && node.kind === "file");
  const style = { left: x - W / 2, top: y - H / 2, width: W, height: H };
  const tone = meta ? `tone-${meta.tone}` : "";
  const base = cn(
    "absolute rounded-card border bg-card text-fg outline-none",
    tone,
    selected ? "border-accent bg-soft" : "border-border hover:border-faint hover:bg-hover",
    node.ghost && "border-dashed opacity-80",
    focused && "ring-2 ring-accent ring-offset-2 ring-offset-canvas",
    matched && !selected && "ring-1 ring-info",
  );
  const label = describeNode(node, expanded);
  const common = {
    role: "treeitem" as const,
    id: `gt-node-${index}`,
    "aria-level": node.depth + 1,
    "aria-selected": selected,
    "aria-expanded": node.kind === "dir" && !isRoot ? expanded : undefined,
    "aria-label": label,
    "data-path": node.path,
    title: `${label}${node.change?.old_path ? ` (from ${node.change.old_path})` : ""}`,
    onClick: () => handlers.select(node.path),
    onDoubleClick: () => handlers.open(node),
    onPointerEnter: () => handlers.hover(node.path),
    onPointerLeave: () => handlers.hover(null),
  };

  if (lod === "blocks") {
    // Plain block with a status edge; a letter only when it can still be read.
    return (
      <div {...common} style={style} className={cn(base, "overflow-hidden")}>
        {meta && <span className="tone-bar absolute inset-y-0 left-0 w-2" />}
        {meta && zoom >= 0.3 && <span className="tone-text absolute right-2 top-1/2 -translate-y-1/2 font-mono text-[26px] font-semibold leading-none">{meta.abbr}</span>}
      </div>
    );
  }
  if (lod === "compact") {
    const size = minTextWorldSize(zoom);
    const chars = Math.floor((W - 56) / (size * 0.58));
    return (
      <div {...common} style={style} className={cn(base, "flex items-center gap-2 overflow-hidden pl-3 pr-2")}>
        {meta && <span className="tone-bar absolute inset-y-0 left-0 w-1.5" />}
        <span className={cn("min-w-0 flex-1 whitespace-nowrap leading-none", strike && "line-through")} style={{ fontSize: size }}>{middleEllipsis(node.name || node.path, chars)}</span>
        {meta && <span className="tone-text shrink-0 font-mono font-semibold leading-none" style={{ fontSize: size }}>{meta.abbr}</span>}
      </div>
    );
  }

  const extra = subline(node);
  const showStats = node.kind === "file" && node.change && (node.change.additions !== null || node.change.deletions !== null);
  const areas = node.change && (node.change.staged || node.change.unstaged) ? node.change : null;
  const second = extra || showStats || areas;
  return (
    <div {...common} style={style} className={cn(base, "flex items-center gap-1.5 overflow-hidden pl-2.5 pr-1")}>
      {meta && <span className="tone-bar absolute inset-y-0 left-0 w-[3px]" />}
      {node.kind === "dir" && !isRoot ? (
        <button
          type="button"
          tabIndex={-1}
          aria-label={expanded ? "Collapse" : "Expand"}
          onClick={(e) => { e.stopPropagation(); handlers.toggle(node.path); }}
          onDoubleClick={(e) => e.stopPropagation()}
          className="-ml-1 shrink-0 rounded p-0.5 text-muted hover:bg-hover hover:text-fg"
        >
          <ChevronRight size={13} className={cn("transition-transform", expanded && "rotate-90")} />
        </button>
      ) : <span className="w-1 shrink-0" />}
      <TypeIcon node={node} />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5">
          <span className={cn("truncate text-[12.5px] leading-[1.25]", node.kind === "dir" ? "font-medium" : "", isRoot && "font-semibold", strike && "line-through")}>
            {node.replacement ? (node.replacement.from === "file" ? `${node.name} → ${node.name}/` : `${node.name}/ → ${node.name}`) : node.name}
          </span>
          {node.kind === "dir" && !expanded && node.files > 0 && <span className="shrink-0 text-[10.5px] tabular-nums text-faint" title={`${node.files} files`}>{node.files}</span>}
        </div>
        {second && (
          <div className="flex items-center gap-1.5 leading-[1.2]">
            {showStats && <LineStats additions={node.change!.additions} deletions={node.change!.deletions} />}
            {areas && <AreaMarks change={areas} />}
            {extra && <span className="truncate text-[10.5px] text-muted">{extra}</span>}
          </div>
        )}
      </div>
      {node.kind === "dir" ? (
        <>
          {hiddenRelations > 0 && <span title={`${hiddenRelations} rename relation${hiddenRelations > 1 ? "s" : ""} point into this directory`} className="tone-info tone-chip shrink-0 rounded-input px-1 font-mono text-[10px]">↔{hiddenRelations}</span>}
          <CountChips counts={node.counts} max={3} />
        </>
      ) : status && <StatusGlyph status={status} />}
      {viewed && <span title="Viewed" aria-label="Viewed" className="shrink-0 text-accent"><Check size={12} /></span>}
      <Menu>
        <MenuTrigger asChild>
          <button
            type="button"
            tabIndex={-1}
            aria-label={`Actions for ${node.name}`}
            onClick={(e) => e.stopPropagation()}
            onDoubleClick={(e) => e.stopPropagation()}
            className="shrink-0 rounded p-0.5 text-faint hover:bg-hover hover:text-fg data-[state=open]:bg-hover"
          >
            <MoreHorizontal size={14} />
          </button>
        </MenuTrigger>
        <MenuContent align="end">
          {(node.kind === "file" || node.replacement?.fileChange || node.renameTo) && <MenuItem onSelect={() => handlers.open(node)}>Open diff in editor</MenuItem>}
          {node.kind === "dir" && !isRoot && <MenuItem onSelect={() => handlers.toggle(node.path)}>{expanded ? "Collapse" : hasKids ? "Expand" : "Expand (nothing visible)"}</MenuItem>}
          <MenuItem onSelect={() => handlers.center(node.path)}>Center in canvas</MenuItem>
          {node.change && <MenuItem onSelect={() => handlers.setViewed(node, !viewed)}>{viewed ? "Mark as not viewed" : "Mark as viewed"}</MenuItem>}
          <MenuSeparator />
          <MenuItem onSelect={() => copyText(node.path || node.name, "Path")}>Copy path</MenuItem>
        </MenuContent>
      </Menu>
    </div>
  );
}

export const TreeNodeCard = memo(NodeCard);
