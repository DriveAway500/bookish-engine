import { useDraggable } from "@dnd-kit/core";
import { ChevronDown, EyeOff, FileText, Folder, Image as ImageIcon, MoreHorizontal } from "lucide-react";
import type { KeyboardEvent, MouseEvent as RMouseEvent } from "react";
import { useStructureStore, useUiConfigStore, type Excerpt, type PieceLayout } from "@/state";
import { useFileOps, useOpenFile } from "@/hooks";
import { ContextContent, ContextItem, ContextMenu, ContextSeparator, ContextTrigger, Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@/shared/ui/menu";
import { StatusDot } from "@/shared/ui/misc";
import { basename, isImage } from "@/lib/paths";
import { ProjectImage } from "@/lib/markdown";
import { cn } from "@/lib/utils";
import { HEADER_H, PIECE_COLORS, cardBg, type Side } from "./geometry";

interface Props {
  path: string;
  isDirectory: boolean;
  layout: PieceLayout;
  zoom: number;
  selected: boolean;
  excerpt?: Excerpt;
  color?: string;
  unversioned: boolean;
  offset?: { dx: number; dy: number };
  onSelect: (path: string, multi: boolean) => void;
  onOpenDirectory: (path: string) => void;
  /** A connection drag is in progress somewhere on the canvas (dots show on every piece). */
  linking: boolean;
  /** The connection drag is currently hovering this piece. */
  linkTarget: boolean;
  onConnectStart: (path: string, side: Side, event: React.PointerEvent) => void;
}

const MIN_W = 168, MIN_H = 96;
const SIDES: Side[] = ["top", "right", "bottom", "left"];
const SIDE_POS: Record<Side, string> = {
  top: "left-1/2 top-0 -translate-x-1/2 -translate-y-1/2",
  right: "left-full top-1/2 -translate-x-1/2 -translate-y-1/2",
  bottom: "left-1/2 top-full -translate-x-1/2 -translate-y-1/2",
  left: "left-0 top-1/2 -translate-x-1/2 -translate-y-1/2",
};
type Corner = "nw" | "ne" | "sw" | "se";
const CORNERS: Record<Corner, string> = {
  nw: "-left-1 -top-1 cursor-nwse-resize", ne: "-right-1 -top-1 cursor-nesw-resize",
  sw: "-left-1 -bottom-1 cursor-nesw-resize", se: "-right-1 -bottom-1 cursor-nwse-resize",
};

export function Piece({ path, isDirectory, layout, zoom, selected, excerpt, color, unversioned, offset, onSelect, onOpenDirectory, linking, linkTarget, onConnectStart }: Props) {
  const { attributes, listeners, setNodeRef } = useDraggable({ id: path });
  const openFile = useOpenFile();
  const ops = useFileOps();
  const update = useStructureStore((s) => s.updatePiece);
  const compact = zoom < 0.6;
  // keep the dots a usable size on screen regardless of zoom
  const dot = Math.min(24, Math.max(8, 10 / zoom));
  const hit = dot + 10;
  const h = layout.collapsed ? HEADER_H : layout.h;
  const fileName = basename(path);
  const fileStem = fileName.replace(/\.[^.]+$/, "");
  const documentTitle = excerpt?.title?.trim() ?? "";
  const showDocumentTitle = Boolean(documentTitle) && documentTitle.toLocaleLowerCase() !== fileStem.toLocaleLowerCase() && documentTitle.toLocaleLowerCase() !== fileName.toLocaleLowerCase();

  const startResize = (corner: Corner) => (e: React.PointerEvent) => {
    e.stopPropagation(); e.preventDefault();
    const sx = e.clientX, sy = e.clientY, o = { ...layout };
    const move = (ev: PointerEvent) => {
      const dx = (ev.clientX - sx) / zoom, dy = (ev.clientY - sy) / zoom;
      const west = corner === "nw" || corner === "sw", north = corner === "nw" || corner === "ne";
      const w = Math.max(MIN_W, o.w + (west ? -dx : dx)), hh = Math.max(MIN_H, o.h + (north ? -dy : dy));
      update(path, { w, h: hh, x: west ? o.x + (o.w - w) : o.x, y: north ? o.y + (o.h - hh) : o.y });
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
  };

  const image = !isDirectory && isImage(path);
  const ignored = layout.ignored === true;
  const ignoreLabel = `${ignored ? "Restore" : "Ignore"} ${isDirectory ? "directory" : "item"}`;
  const actions = [
    ...(isDirectory ? [{ label: "Open directory canvas", run: () => onOpenDirectory(path) }] : image ? [
      { label: "Open in editor", run: () => void openFile(path) },
      { label: "Open in external viewer", run: () => void ops.openInExternalEditor(path) },
    ] : [
      { label: "Open in editor", run: () => void openFile(path) },
      { label: "Open in external editor", run: () => void ops.openInExternalEditor(path) },
      { label: "View history", run: () => void ops.viewHistory(path) },
    ]),
    { label: layout.collapsed ? "Expand" : "Collapse", run: () => update(path, { collapsed: !layout.collapsed }) },
    // Ignoring only leaves the item out of the generated preview and export: nothing is deleted or disconnected.
    { label: ignoreLabel, run: () => update(path, { ignored: !ignored }) },
  ];
  const setColor = (value: string | null) => useUiConfigStore.getState().setPieceColor(path, value);
  const remove = () => useStructureStore.getState().removePiece(path);

  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.target !== event.currentTarget) return;
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      event.stopPropagation();
      onSelect(path, event.metaKey || event.ctrlKey);
      return;
    }
    if (!selected || !["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(event.key)) return;
    event.preventDefault();
    event.stopPropagation();
    const step = event.shiftKey ? 10 : 1;
    const dx = event.key === "ArrowLeft" ? -step : event.key === "ArrowRight" ? step : 0;
    const dy = event.key === "ArrowUp" ? -step : event.key === "ArrowDown" ? step : 0;
    const state = useStructureStore.getState();
    const group = state.selection.includes(path) ? state.selection : [path];
    for (const piecePath of group) {
      const current = state.canvas?.pieces[piecePath];
      if (current) state.updatePiece(piecePath, { x: current.x + dx, y: current.y + dy });
    }
  };

  return (
    <ContextMenu>
      <ContextTrigger asChild>
        <div
          ref={setNodeRef}
          {...attributes}
          {...listeners}
          role="button"
          tabIndex={0}
          aria-pressed={selected}
          data-piece
          data-piece-path={path}
          aria-label={`${fileName}${selected ? " (selected)" : ""}`}
          onClick={(event: RMouseEvent) => onSelect(path, event.metaKey || event.ctrlKey)}
          onDoubleClick={(event) => {
            if (isDirectory) { event.stopPropagation(); onOpenDirectory(path); }
          }}
          onKeyDown={handleKeyDown}
          style={{ left: layout.x + (offset?.dx ?? 0), top: layout.y + (offset?.dy ?? 0), width: layout.w, height: h, background: cardBg(color) }}
          className={cn(
            "group absolute flex cursor-grab touch-none select-none flex-col rounded-[8px] border bg-card shadow-[0_1px_2px_rgba(40,50,40,.06)] transition-shadow duration-150 active:cursor-grabbing focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent",
            selected ? "z-10 border-[1.5px] border-accent shadow-[0_4px_14px_rgba(40,60,45,.14)]" : "border-border",
            ignored && "border-dashed opacity-55",
            linkTarget && "ring-2 ring-accent",
          )}
        >
          <div className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-[7px]">
          <div className="flex h-[38px] shrink-0 items-center gap-2 border-b border-border px-3 text-xs">
            {isDirectory
              ? <Folder size={14} className="shrink-0 text-accent" />
              : image ? <ImageIcon size={13} className="shrink-0 text-accent" /> : <FileText size={13} className="shrink-0 text-accent" />}
            <span title={path} className="truncate text-fg">{fileName}</span>
            <span className="ml-auto flex items-center gap-1.5">
              {ignored && <span title="Ignored: left out of the preview and the export" aria-label="Ignored" className="flex items-center gap-1 text-[10px] text-muted"><EyeOff size={12} />Ignored</span>}
              {unversioned && <StatusDot tone="amber" title="Changes not yet in a version" />}
              {layout.collapsed ? (
                <button type="button" onPointerDown={(event) => event.stopPropagation()} onClick={(event) => { event.stopPropagation(); update(path, { collapsed: false }); }} aria-label="Expand piece" className="text-muted hover:text-fg"><ChevronDown size={14} /></button>
              ) : (
                <Menu>
                  <MenuTrigger asChild>
                    <button type="button" onPointerDown={(event) => event.stopPropagation()} onClick={(event) => event.stopPropagation()} aria-label="Piece actions" className="rounded text-muted hover:text-fg"><MoreHorizontal size={15} /></button>
                  </MenuTrigger>
                  <MenuContent align="end">
                    {actions.map((action) => <MenuItem key={action.label} onSelect={action.run}>{action.label}</MenuItem>)}
                    <MenuSeparator />
                    {PIECE_COLORS.map((pieceColor) => <MenuItem key={pieceColor.key} onSelect={() => setColor(pieceColor.value)}><span className="h-2.5 w-2.5 rounded-full border border-border" style={{ background: pieceColor.value ?? "var(--card)" }} />{pieceColor.label}</MenuItem>)}
                    <MenuSeparator />
                    <MenuItem danger onSelect={remove}>Remove from canvas</MenuItem>
                  </MenuContent>
                </Menu>
              )}
            </span>
          </div>

          {!layout.collapsed && (
            <div className="min-h-0 flex-1 overflow-hidden px-4 pb-3 pt-3.5">
              {isDirectory ? (
                <div className="flex h-full flex-col items-center justify-center gap-2 text-center text-muted">
                  <Folder size={26} strokeWidth={1.4} />
                  <span className="text-xs">Directory canvas</span>
                  <span className="text-[10px]">Double-click to open</span>
                </div>
              ) : image ? (
                <div className="flex h-full items-center justify-center">
                  <ProjectImage path={path} alt={fileStem} className="max-h-full max-w-full rounded object-contain" />
                </div>
              ) : (<>
              {showDocumentTitle && <h3 className={cn("font-serif font-medium leading-snug", compact ? "text-[26px]" : "text-[21px]")}>{documentTitle}</h3>}
              {!compact && (!excerpt ? (
                <div role="status" aria-label="Loading preview" className="mt-2.5 space-y-2.5">
                  <span className="block h-2.5 w-4/5 animate-pulse rounded bg-hover" />
                  <span className="block h-2.5 w-full animate-pulse rounded bg-hover" />
                  <span className="block h-2.5 w-3/5 animate-pulse rounded bg-hover" />
                </div>
              ) : (
                <p className={cn("font-serif text-[13px] leading-[1.7] text-muted", showDocumentTitle ? "mt-2.5" : "mt-0", "line-clamp-4")}>
                  {excerpt.excerpt?.trim() || "Empty file"}
                </p>
              ))}
              </>)}
            </div>
          )}

          </div>

          {SIDES.map((side) => (
            <span
              key={side}
              data-connect-handle
              aria-hidden="true"
              onPointerDown={(event) => { event.stopPropagation(); event.preventDefault(); onConnectStart(path, side, event); }}
              onClick={(event) => event.stopPropagation()}
              style={{ width: hit, height: hit }}
              className={cn(
                "absolute z-20 flex cursor-crosshair items-center justify-center transition-opacity duration-100",
                SIDE_POS[side],
                selected || linking ? "opacity-100" : "pointer-events-none opacity-0 group-hover:pointer-events-auto group-hover:opacity-100",
              )}
            >
              <span style={{ width: dot, height: dot }} className="rounded-full border-[1.5px] border-accent bg-card transition-transform hover:scale-125" />
            </span>
          ))}

          {selected && !layout.collapsed && (Object.keys(CORNERS) as Corner[]).map((corner) => (
            <span key={corner} onPointerDown={startResize(corner)} className={cn("absolute h-2.5 w-2.5 rounded-[2px] border border-accent bg-card", CORNERS[corner])} />
          ))}
        </div>
      </ContextTrigger>
      <ContextContent>
        {actions.map((action) => <ContextItem key={action.label} onSelect={action.run}>{action.label}</ContextItem>)}
        <ContextSeparator />
        {PIECE_COLORS.map((pieceColor) => <ContextItem key={pieceColor.key} onSelect={() => setColor(pieceColor.value)}><span className="h-2.5 w-2.5 rounded-full border border-border" style={{ background: pieceColor.value ?? "var(--card)" }} />{pieceColor.label}</ContextItem>)}
        <ContextSeparator />
        <ContextItem danger onSelect={remove}>Remove from canvas</ContextItem>
      </ContextContent>
    </ContextMenu>
  );
}
