import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { DndContext, PointerSensor, useSensor, useSensors, type DragEndEvent, type DragMoveEvent, type DragStartEvent } from "@dnd-kit/core";
import { ChevronRight, FileText, Folder, Hand, Link2, MoreHorizontal, MousePointer2 } from "lucide-react";
import { useProjectStore, useStructureStore, useUiConfigStore } from "@/state";
import { useCanvasActions, useFileOps, useOpenFile, useSelectFolder, useUnversioned } from "@/hooks";
import { Button } from "@/shared/ui/button";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "@/shared/ui/menu";
import { EmptyState, Eyebrow, Spinner } from "@/shared/ui/misc";
import { clamp, cn } from "@/lib/utils";
import { isDirectChild, isHidden, isMarkdown, isProjectMetadataPath, segments } from "@/lib/paths";
import { Piece } from "./Piece";
import { ConnectionArrow, ConnectionLabel } from "./Connection";
import { CanvasToolbar } from "./CanvasToolbar";
import { effectiveRect, type Rect } from "./geometry";

export const CANVAS_DRAG_MIME = "application/x-mosaic-path";
const MIN_Z = 0.25, MAX_Z = 2;

export function Canvas() {
  const folder = useStructureStore((s) => s.selectedFolder);
  const canvas = useStructureStore((s) => s.canvas);
  const loading = useStructureStore((s) => s.canvasLoading);
  const selection = useStructureStore((s) => s.selection);
  const tool = useStructureStore((s) => s.tool);
  const excerpts = useStructureStore((s) => s.excerpts);
  const pieceColors = useUiConfigStore((s) => s.pieceColors);
  const unversioned = useUnversioned();
  const openFile = useOpenFile();
  const ops = useFileOps();
  const { createPieceAt, addExistingPiece } = useCanvasActions();

  const surface = useRef<HTMLDivElement>(null);
  const [view, setView] = useState({ x: 0, y: 0, zoom: 1 });
  const [size, setSize] = useState({ w: 0, h: 0 });
  const [live, setLive] = useState<{ path: string; dx: number; dy: number } | null>(null);
  const [selConn, setSelConn] = useState<number | null>(null);
  const [editConn, setEditConn] = useState<number | null>(null);
  const justDragged = useRef(false);
  const space = useRef(false);
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 4 } }));
  const hasCanvas = canvas !== null;

  // adopt the persisted view when another canvas loads
  useEffect(() => {
    if (canvas) setView({ x: canvas.view_state.pan_x, y: canvas.view_state.pan_y, zoom: canvas.view_state.zoom || 1 });
    setSelConn(null); setEditConn(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [canvas?.folder]);

  // persist pan/zoom (the store debounces the actual write)
  useEffect(() => {
    const t = setTimeout(() => {
      const c = useStructureStore.getState().canvas;
      if (!c) return;
      const v = c.view_state;
      if (Math.abs(v.pan_x - view.x) > 0.5 || Math.abs(v.pan_y - view.y) > 0.5 || Math.abs(v.zoom - view.zoom) > 0.001)
        useStructureStore.getState().setViewState({ x: view.x, y: view.y }, view.zoom);
    }, 400);
    return () => clearTimeout(t);
  }, [view]);

  useEffect(() => {
    const el = surface.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setSize({ w: el.clientWidth, h: el.clientHeight }));
    ro.observe(el);
    setSize({ w: el.clientWidth, h: el.clientHeight });
    return () => ro.disconnect();
  }, [hasCanvas]);

  const zoomAt = useCallback((px: number, py: number, f: number) => {
    setView((v) => { const z = clamp(v.zoom * f, MIN_Z, MAX_Z); const k = z / v.zoom; return { zoom: z, x: px - (px - v.x) * k, y: py - (py - v.y) * k }; });
  }, []);

  useEffect(() => {
    const el = surface.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const r = el.getBoundingClientRect();
      if (e.ctrlKey || e.metaKey) zoomAt(e.clientX - r.left, e.clientY - r.top, Math.exp(-e.deltaY * 0.0022));
      else setView((v) => ({ ...v, x: v.x - e.deltaX, y: v.y - e.deltaY }));
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [hasCanvas, zoomAt]);

  useEffect(() => {
    const typing = (t: EventTarget | null) => t instanceof HTMLElement && (t.closest("input,textarea,.cm-editor,[contenteditable=true]") !== null);
    const down = (e: KeyboardEvent) => {
      if (typing(e.target)) return;
      if (e.code === "Space") space.current = true;
      if ((e.key === "Delete" || e.key === "Backspace") && selConn !== null) { useStructureStore.getState().removeConnection(selConn); setSelConn(null); }
    };
    const up = (e: KeyboardEvent) => { if (e.code === "Space") space.current = false; };
    window.addEventListener("keydown", down); window.addEventListener("keyup", up);
    return () => { window.removeEventListener("keydown", down); window.removeEventListener("keyup", up); };
  }, [selConn]);

  const toWorld = (cx: number, cy: number) => {
    const rect = surface.current?.getBoundingClientRect();
    const left = rect?.left ?? 0;
    const top = rect?.top ?? 0;
    return { x: (cx - left - view.x) / view.zoom, y: (cy - top - view.y) / view.zoom };
  };
  
  const pieces = useMemo(() => Object.entries(canvas?.pieces ?? {}), [canvas?.pieces]);
  const bounds = useMemo(() => {
    if (!pieces.length) return null;
    const rs = pieces.map(([, l]) => effectiveRect(l));
    const x0 = Math.min(...rs.map((r) => r.x)), y0 = Math.min(...rs.map((r) => r.y));
    return { x: x0, y: y0, w: Math.max(...rs.map((r) => r.x + r.w)) - x0, h: Math.max(...rs.map((r) => r.y + r.h)) - y0 };
  }, [pieces]);

  const fit = useCallback(() => {
    if (!bounds || !size.w) return;
    const z = clamp(Math.min((size.w - 120) / bounds.w, (size.h - 160) / bounds.h), MIN_Z, 1.25);
    setView({ zoom: z, x: (size.w - bounds.w * z) / 2 - bounds.x * z, y: (size.h - bounds.h * z) / 2 - bounds.y * z });
  }, [bounds, size]);

  const offsetFor = (path: string) =>
    live && (path === live.path || (selection.includes(live.path) && selection.includes(path))) ? { dx: live.dx, dy: live.dy } : undefined;
  const rectOf = (path: string): Rect | null => {
    const l = canvas?.pieces[path];
    if (!l) return null;
    const o = offsetFor(path);
    return effectiveRect(l, o?.dx, o?.dy);
  };

  const onSelect = (path: string, multi: boolean) => {
    if (justDragged.current) return;
    const s = useStructureStore.getState();
    if (multi) s.setSelection(selection.includes(path) ? selection.filter((p) => p !== path) : [...selection, path]);
    else { s.setSelection([path]); void openFile(path); }
  };

  const onDragStart = (e: DragStartEvent) => {
    const id = String(e.active.id);
    if (!selection.includes(id)) useStructureStore.getState().setSelection([id]);
  };
  const onDragMove = (e: DragMoveEvent) => setLive({ path: String(e.active.id), dx: e.delta.x / view.zoom, dy: e.delta.y / view.zoom });
  const onDragEnd = (e: DragEndEvent) => {
    const id = String(e.active.id);
    const dx = e.delta.x / view.zoom, dy = e.delta.y / view.zoom;
    const group = selection.includes(id) ? selection : [id];
    const s = useStructureStore.getState();
    for (const p of group) { const l = s.canvas?.pieces[p]; if (l) s.updatePiece(p, { x: Math.round(l.x + dx), y: Math.round(l.y + dy) }); }
    setLive(null);
    justDragged.current = true;
    setTimeout(() => { justDragged.current = false; }, 60);
  };

  const onBgPointerDown = (e: React.PointerEvent) => {
    if ((e.target as HTMLElement).closest("[data-piece],[data-label]")) return;
    setSelConn(null);
    if (tool === "hand" || e.button === 1 || space.current) {
      e.preventDefault();
      const sx = e.clientX, sy = e.clientY, o = view;
      const move = (ev: PointerEvent) => setView((v) => ({ ...v, x: o.x + ev.clientX - sx, y: o.y + ev.clientY - sy }));
      const up = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); };
      window.addEventListener("pointermove", move); window.addEventListener("pointerup", up);
    } else if (selection.length) useStructureStore.getState().setSelection([]);
  };

  const connect = () => {
    if (selection.length !== 2) return;
    const id = useStructureStore.getState().addConnection(selection[0], selection[1], "");
    if (id !== null) { setSelConn(id); setEditConn(id); }
  };

  if (folder === null) return <EmptyState title="Select a folder to view its canvas" className="canvas-dots" />;
  if (folder === "") return <ProjectRootFiles />;

  const crumbs = segments(folder);
  const folderTitle = (crumbs[crumbs.length - 1] ?? "project").replace(/[-_]/g, " ").toUpperCase();

  return (
    <div className="flex h-full min-w-0 flex-col bg-bg">
      <div className="flex h-12 shrink-0 items-center justify-between border-b border-border px-5">
        <nav className="flex min-w-0 items-center gap-1.5 text-[13px] text-muted" aria-label="Folder">
          {crumbs.length === 0 && <span className="font-semibold text-fg">project</span>}
          {crumbs.map((c, i) => (
            <span key={i} className="flex items-center gap-1.5">
              {i > 0 && <ChevronRight size={12} />}
              <span className={cn(i === crumbs.length - 1 && "font-semibold text-fg")}>{c}</span>
            </span>
          ))}
        </nav>
        <div className="flex items-center gap-0.5">
          {loading && <Spinner className="mr-2" />}
          <Button variant="ghost" size="icon" aria-pressed={tool === "select"} className={cn(tool === "select" && "bg-hover text-fg")} onClick={() => useStructureStore.getState().setTool("select")} title="Select"><MousePointer2 size={15} /></Button>
          <Button variant="ghost" size="icon" aria-pressed={tool === "hand"} className={cn(tool === "hand" && "bg-hover text-fg")} onClick={() => useStructureStore.getState().setTool("hand")} title="Pan"><Hand size={15} /></Button>
          <Button variant="ghost" size="icon" disabled={selection.length !== 2} onClick={connect} title="Connect the two selected pieces"><Link2 size={15} /></Button>
          <Menu>
            <MenuTrigger asChild><Button variant="ghost" size="icon" aria-label="Canvas actions"><MoreHorizontal size={15} /></Button></MenuTrigger>
            <MenuContent align="end">
              <MenuItem onSelect={() => { const p = toWorld((surface.current?.getBoundingClientRect().left ?? 0) + size.w / 2 - 130, (surface.current?.getBoundingClientRect().top ?? 0) + size.h / 2 - 80); void createPieceAt(p); }}>Add piece</MenuItem>
              <MenuItem onSelect={fit}>Fit to screen</MenuItem>
              <MenuItem onSelect={() => void useStructureStore.getState().reloadCanvas()}>Reload canvas</MenuItem>
            </MenuContent>
          </Menu>
        </div>
      </div>

      {!canvas ? (
        <div className="canvas-dots relative flex-1">{loading ? <div className="flex h-full items-center justify-center"><Spinner /></div> : <EmptyState title="Could not load this canvas" />}</div>
      ) : pieces.length === 0 ? (
        <EmptyState className="canvas-dots flex-1" title="This folder has no files yet" action={<Button variant="primary" onClick={() => void ops.newFile(folder)}>+ New file</Button>} />
      ) : (
        <div
          ref={surface}
          className="canvas-dots relative flex-1 overflow-hidden"
          style={{ backgroundSize: `${24 * view.zoom}px ${24 * view.zoom}px`, backgroundPosition: `${view.x}px ${view.y}px`, cursor: tool === "hand" ? "grab" : "default" }}
          onPointerDown={onBgPointerDown}
          onDoubleClick={(e) => { if (!(e.target as HTMLElement).closest("[data-piece],[data-label]")) void createPieceAt(toWorld(e.clientX, e.clientY)); }}
          onDragOver={(e) => { if (e.dataTransfer.types.includes(CANVAS_DRAG_MIME)) e.preventDefault(); }}
          onDrop={(e) => { const p = e.dataTransfer.getData(CANVAS_DRAG_MIME); if (p) { e.preventDefault(); const w = toWorld(e.clientX, e.clientY); void addExistingPiece(p, { x: Math.round(w.x - 130), y: Math.round(w.y - 19) }); } }}
        >
          <Eyebrow className="pointer-events-none absolute left-8 top-8">{folderTitle}</Eyebrow>

          <div className="absolute left-0 top-0 origin-top-left" style={{ transform: `translate(${view.x}px, ${view.y}px) scale(${view.zoom})` }}>
            <svg className="pointer-events-none absolute left-0 top-0 overflow-visible" width="1" height="1" aria-hidden>
              {canvas.connections.map((c) => {
                const a = rectOf(c.from), b = rectOf(c.to);
                return a && b ? <ConnectionArrow key={c.id} conn={c} a={a} b={b} styleKey={`${canvas.folder}:${c.id}`} selected={selConn === c.id} onSelect={setSelConn} /> : null;
              })}
            </svg>

            <DndContext sensors={sensors} onDragStart={onDragStart} onDragMove={onDragMove} onDragEnd={onDragEnd} onDragCancel={() => setLive(null)}>
              {pieces.map(([path, layout]) => (
                <Piece
                  key={path} path={path} layout={layout} zoom={view.zoom} selected={selection.includes(path)}
                  excerpt={excerpts[path]} color={pieceColors[path]} unversioned={unversioned.has(path)}
                  offset={offsetFor(path)} onSelect={onSelect}
                />
              ))}
            </DndContext>

            {canvas.connections.map((c) => {
              const a = rectOf(c.from), b = rectOf(c.to);
              return a && b ? (
                <ConnectionLabel key={c.id} conn={c} a={a} b={b} styleKey={`${canvas.folder}:${c.id}`} selected={selConn === c.id} editing={editConn === c.id} onSelect={setSelConn} onEdit={setEditConn} />
              ) : null;
            })}
          </div>

          <MiniMap bounds={bounds} pieces={pieces.map(([, l]) => effectiveRect(l))} view={view} size={size} />
          <CanvasToolbar zoom={view.zoom} onZoom={(f) => zoomAt(size.w / 2, size.h / 2, f)} onFit={fit} />
        </div>
      )}
    </div>
  );
}

/** Shown only when the content does not fit the viewport. */
function MiniMap({ bounds, pieces, view, size }: { bounds: Rect | null; pieces: Rect[]; view: { x: number; y: number; zoom: number }; size: { w: number; h: number } }) {
  if (!bounds || !size.w) return null;
  const vp = { x: -view.x / view.zoom, y: -view.y / view.zoom, w: size.w / view.zoom, h: size.h / view.zoom };
  const inside = bounds.x >= vp.x && bounds.y >= vp.y && bounds.x + bounds.w <= vp.x + vp.w && bounds.y + bounds.h <= vp.y + vp.h;
  if (inside) return null;
  const ux = Math.min(bounds.x, vp.x), uy = Math.min(bounds.y, vp.y);
  const uw = Math.max(bounds.x + bounds.w, vp.x + vp.w) - ux, uh = Math.max(bounds.y + bounds.h, vp.y + vp.h) - uy;
  const W = 168, H = 108, k = Math.min(W / uw, H / uh);
  return (
    <svg width={W} height={H} className="pointer-events-none absolute bottom-16 right-6 rounded-card border border-border bg-card/90" aria-hidden>
      {pieces.map((r, i) => <rect key={i} x={(r.x - ux) * k} y={(r.y - uy) * k} width={Math.max(2, r.w * k)} height={Math.max(2, r.h * k)} fill="var(--faint)" opacity=".6" rx="1" />)}
      <rect x={(vp.x - ux) * k} y={(vp.y - uy) * k} width={vp.w * k} height={vp.h * k} fill="none" stroke="var(--accent)" strokeWidth="1.5" />
    </svg>
  );
}


/** The project root is a file list, not a canvas. */
function ProjectRootFiles() {
  const tree = useProjectStore((state) => state.tree);
  const selectFolder = useSelectFolder();
  const openFile = useOpenFile();
  const ops = useFileOps();
  const entries = useMemo(() => tree
    .filter((entry) => isDirectChild(entry.path, "") && !isHidden(entry.path) && !isProjectMetadataPath(entry.path))
    .sort((a, b) => a.kind === b.kind ? a.path.localeCompare(b.path) : a.kind === "Dir" ? -1 : 1), [tree]);

  return (
    <section className="flex h-full min-w-0 flex-col bg-bg" aria-label="Project root files">
      <div className="flex h-12 shrink-0 items-center border-b border-border px-5">
        <h2 className="text-[13px] font-semibold">Project root</h2>
        <span className="ml-3 text-xs text-muted">The root has no canvas</span>
      </div>
      <div className="scroll-y min-h-0 flex-1 p-5">
        {entries.length ? (
          <ul className="max-w-2xl divide-y divide-border rounded-card border border-border bg-card">
            {entries.map((entry) => {
              const directory = entry.kind === "Dir";
              const markdown = !directory && isMarkdown(entry.path);
              return (
                <li key={entry.path}>
                  <button
                    onClick={() => directory ? void selectFolder(entry.path) : markdown ? void openFile(entry.path) : void ops.revealOnDisk(entry.path)}
                    className="flex w-full items-center gap-2 px-3 py-2.5 text-left text-[13px] hover:bg-hover"
                  >
                    {directory ? <Folder size={14} className="text-muted" /> : <FileText size={14} className="text-muted" />}
                    <span className="truncate">{entry.path}</span>
                    {!markdown && !directory && <span className="ml-auto text-[10px] text-faint">Reveal on disk</span>}
                  </button>
                </li>
              );
            })}
          </ul>
        ) : <div className="flex h-full flex-col items-center justify-center gap-2 text-center text-muted"><p>This project root is empty</p><p className="text-xs">Create a folder or Markdown file to start organizing your work.</p></div>}
      </div>
    </section>
  );
}
