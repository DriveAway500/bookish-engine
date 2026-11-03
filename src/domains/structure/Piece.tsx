import { useDraggable } from "@dnd-kit/core";
import { ChevronDown, FileText, MoreHorizontal } from "lucide-react";
import type { MouseEvent as RMouseEvent } from "react";
import { useStructureStore, useUiConfigStore, type Excerpt, type PieceLayout } from "@/state";
import { useFileOps, useOpenFile } from "@/hooks";
import { ContextContent, ContextItem, ContextMenu, ContextSeparator, ContextTrigger, Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@/shared/ui/menu";
import { StatusDot } from "@/shared/ui/misc";
import { basename } from "@/lib/paths";
import { cn } from "@/lib/utils";
import { HEADER_H, PIECE_COLORS, cardBg } from "./geometry";

interface Props {
  path: string;
  layout: PieceLayout;
  zoom: number;
  selected: boolean;
  excerpt?: Excerpt;
  color?: string;
  unversioned: boolean;
  offset?: { dx: number; dy: number };
  onSelect: (path: string, multi: boolean) => void;
}

const MIN_W = 168, MIN_H = 96;
type Corner = "nw" | "ne" | "sw" | "se";
const CORNERS: Record<Corner, string> = {
  nw: "-left-1 -top-1 cursor-nwse-resize", ne: "-right-1 -top-1 cursor-nesw-resize",
  sw: "-left-1 -bottom-1 cursor-nesw-resize", se: "-right-1 -bottom-1 cursor-nwse-resize",
};

export function Piece({ path, layout, zoom, selected, excerpt, color, unversioned, offset, onSelect }: Props) {
  const { attributes, listeners, setNodeRef } = useDraggable({ id: path });
  const openFile = useOpenFile();
  const ops = useFileOps();
  const update = useStructureStore((s) => s.updatePiece);
  const compact = zoom < 0.6; // semantic zoom: titles only
  const h = layout.collapsed ? HEADER_H : layout.h;

  const startResize = (corner: Corner) => (e: React.PointerEvent) => {
    e.stopPropagation(); e.preventDefault();
    const sx = e.clientX, sy = e.clientY, o = { ...layout };
    const move = (ev: PointerEvent) => {
      const dx = (ev.clientX - sx) / zoom, dy = (ev.clientY - sy) / zoom;
      const west = corner === "nw" || corner === "sw", north = corner === "nw" || corner === "ne";
      const w = Math.max(MIN_W, o.w + (west ? -dx : dx)), hh = Math.max(MIN_H, o.h + (north ? -dy : dy));
      update(path, { w, h: hh, x: west ? o.x + (o.w - w) : o.x, y: north ? o.y + (o.h - hh) : o.y });
    };
    const up = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const actions = [
    { label: "Open in editor", run: () => void openFile(path) },
    { label: "Open in external editor", run: () => void ops.openInExternalEditor(path) },
    { label: layout.collapsed ? "Expand" : "Collapse", run: () => update(path, { collapsed: !layout.collapsed }) },
    { label: "View history", run: () => void ops.viewHistory(path) },
  ];
  const setColor = (v: string | null) => useUiConfigStore.getState().setPieceColor(path, v);
  const remove = () => useStructureStore.getState().removePiece(path);

  return (
    <ContextMenu>
      <ContextTrigger asChild>
        <div
          ref={setNodeRef}
          {...attributes}
          {...listeners}
          role="button"
          data-piece
          aria-label={`${basename(path)}${selected ? " (selected)" : ""}`}
          onClick={(e: RMouseEvent) => onSelect(path, e.metaKey || e.ctrlKey)}
          style={{ left: layout.x + (offset?.dx ?? 0), top: layout.y + (offset?.dy ?? 0), width: layout.w, height: h, background: cardBg(color) }}
          className={cn(
            "group absolute flex cursor-grab touch-none select-none flex-col overflow-hidden rounded-[8px] border bg-card shadow-[0_1px_2px_rgba(40,50,40,.06)] transition-shadow duration-150 active:cursor-grabbing",
            selected ? "z-10 border-[1.5px] border-accent shadow-[0_4px_14px_rgba(40,60,45,.14)]" : "border-border",
          )}
        >
          <div className="flex h-[38px] shrink-0 items-center gap-2 border-b border-border px-3 text-xs">
            <FileText size={13} className="shrink-0 text-accent" />
            <span className="truncate text-fg">{basename(path)}</span>
            <span className="ml-auto flex items-center gap-1.5">
              {unversioned && <StatusDot tone="amber" title="Changes not yet in a version" />}
              {layout.collapsed ? (
                <button onPointerDown={(e) => e.stopPropagation()} onClick={(e) => { e.stopPropagation(); update(path, { collapsed: false }); }} aria-label="Expand piece" className="text-muted hover:text-fg"><ChevronDown size={14} /></button>
              ) : (
                <Menu>
                  <MenuTrigger asChild>
                    <button onPointerDown={(e) => e.stopPropagation()} onClick={(e) => e.stopPropagation()} aria-label="Piece actions" className="rounded text-muted hover:text-fg"><MoreHorizontal size={15} /></button>
                  </MenuTrigger>
                  <MenuContent align="end">
                    {actions.map((a) => <MenuItem key={a.label} onSelect={a.run}>{a.label}</MenuItem>)}
                    <MenuSeparator />
                    {PIECE_COLORS.map((c) => <MenuItem key={c.key} onSelect={() => setColor(c.value)}><span className="h-2.5 w-2.5 rounded-full border border-border" style={{ background: c.value ?? "var(--card)" }} />{c.label}</MenuItem>)}
                    <MenuSeparator />
                    <MenuItem danger onSelect={remove}>Remove from canvas</MenuItem>
                  </MenuContent>
                </Menu>
              )}
            </span>
          </div>

          {!layout.collapsed && (
            <div className="min-h-0 flex-1 overflow-hidden px-4 pb-3 pt-3.5">
              <h3 className={cn("font-serif font-medium leading-snug", compact ? "text-[26px]" : "text-[21px]")}>{excerpt?.title ?? basename(path)}</h3>
              {!compact && <p className="mt-2.5 line-clamp-4 font-serif text-[13px] leading-[1.7] text-muted">{excerpt?.excerpt ?? "Empty file"}</p>}
            </div>
          )}

          {selected && !layout.collapsed && (Object.keys(CORNERS) as Corner[]).map((c) => (
            <span key={c} onPointerDown={startResize(c)} className={cn("absolute h-2.5 w-2.5 rounded-[2px] border border-accent bg-card", CORNERS[c])} />
          ))}
        </div>
      </ContextTrigger>
      <ContextContent>
        {actions.map((a) => <ContextItem key={a.label} onSelect={a.run}>{a.label}</ContextItem>)}
        <ContextSeparator />
        {PIECE_COLORS.map((c) => <ContextItem key={c.key} onSelect={() => setColor(c.value)}><span className="h-2.5 w-2.5 rounded-full border border-border" style={{ background: c.value ?? "var(--card)" }} />{c.label}</ContextItem>)}
        <ContextSeparator />
        <ContextItem danger onSelect={remove}>Remove from canvas</ContextItem>
      </ContextContent>
    </ContextMenu>
  );
}

