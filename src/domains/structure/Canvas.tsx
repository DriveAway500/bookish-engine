import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { DndContext, PointerSensor, useSensor, useSensors, type DragEndEvent, type DragMoveEvent, type DragStartEvent } from "@dnd-kit/core";
import { ChevronRight, FileText, Folder } from "lucide-react";
import { useProjectStore, useStructureStore, useUiConfigStore } from "@/state";
import { useCanvasActions, useFileOps, useOpenFile, useSelectFolder, useUnversioned } from "@/hooks";
import { Button } from "@/shared/ui/button";
import { EmptyState, Spinner } from "@/shared/ui/misc";
import { clamp } from "@/lib/utils";
import { isDirectChild, isHidden, isMarkdown, isProjectMetadataPath, segments } from "@/lib/paths";
import { Piece } from "./Piece";
import { ConnectionArrow, ConnectionLabel } from "./Connection";
import { CanvasToolbar } from "./CanvasToolbar";
import { effectiveRect, MAX_Z, MIN_Z, sidePoint, type Rect, type Side } from "./geometry";

export const CANVAS_DRAG_MIME = "application/x-mosaic-path";

export function Canvas() {
  const folder = useStructureStore((s) => s.selectedFolder);
  const canvas = useStructureStore((s) => s.canvas);
  const loading = useStructureStore((s) => s.canvasLoading);
  const selection = useStructureStore((s) => s.selection);
  const excerpts = useStructureStore((s) => s.excerpts);
  const pieceColors = useUiConfigStore((s) => s.pieceColors);
  const unversioned = useUnversioned();
  const openFile = useOpenFile();
  const selectFolder = useSelectFolder();
  const ops = useFileOps();
  const { createPieceAt, addExistingPiece } = useCanvasActions();

  const surface = useRef<HTMLDivElement>(null);
  const [view, setView] = useState({ x: 0, y: 0, zoom: 1 });
  const [size, setSize] = useState({ w: 0, h: 0 });
  const [live, setLive] = useState<{ path: string; dx: number; dy: number } | null>(null);
  const [selConn, setSelConn] = useState<number | null>(null);
  const [editConn, setEditConn] = useState<number | null>(null);
  const [panning, setPanning] = useState(false);
  const [linking, setLinking] = useState<{ from: string; side: Side; x: number; y: number; target: string | null } | null>(null);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const justDragged = useRef(false);
  const viewRef = useRef(view);
  viewRef.current = view;
  const autoFitFolder = useRef<string | null>(null);
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 4 } }));
  const hasSurface = Boolean(canvas && Object.keys(canvas.pieces).length > 0);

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
  }, [folder, hasSurface]);

  const zoomAt = useCallback((px: number, py: number, f: number) => {
    setView((v) => { const z = clamp(v.zoom * f, MIN_Z, MAX_Z); const k = z / v.zoom; return { zoom: z, x: px - (px - v.x) * k, y: py - (py - v.y) * k }; });
  }, []);

  // wheel: Ctrl/Cmd + wheel zooms, plain wheel scrolls the view
  useEffect(() => {
    const el = surface.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      setMenu(null);
      const r = el.getBoundingClientRect();
      if (e.ctrlKey || e.metaKey) zoomAt(e.clientX - r.left, e.clientY - r.top, Math.exp(-e.deltaY * 0.0022));
      else setView((v) => ({ ...v, x: v.x - e.deltaX, y: v.y - e.deltaY }));
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [folder, hasSurface, zoomAt]);

  // keyboard shortcuts: Delete/Backspace removes the selected connection, Escape clears selection
  useEffect(() => {
    const typing = (target: EventTarget | null) => target instanceof HTMLElement && target.closest("input,textarea,select,.cm-editor,[contenteditable=true]") !== null;
    const down = (event: KeyboardEvent) => {
      if (typing(event.target)) return;
      if ((event.key === "Delete" || event.key === "Backspace") && selConn !== null) {
        event.preventDefault();
        useStructureStore.getState().removeConnection(selConn);
        setSelConn(null);
        setEditConn(null);
      }
      if (event.key === "Escape") {
        setMenu(null);
        useStructureStore.getState().setSelection([]);
        setSelConn(null);
        setEditConn(null);
      }
    };
    window.addEventListener("keydown", down);
    return () => window.removeEventListener("keydown", down);
  }, [selConn]);

  // close the context menu on any pointer press outside of it (capture phase, so a
  // background click can still reopen it at the new position afterwards)
  useEffect(() => {
    if (!menu) return;
    const close = (event: PointerEvent) => {
      if (event.target instanceof Element && event.target.closest("[data-context-menu]")) return;
      setMenu(null);
    };
    window.addEventListener("pointerdown", close, true);
    return () => window.removeEventListener("pointerdown", close, true);
  }, [menu]);

  const toWorld = (cx: number, cy: number) => {
    const rect = surface.current?.getBoundingClientRect();
    const left = rect?.left ?? 0;
    const top = rect?.top ?? 0;
    return { x: (cx - left - view.x) / view.zoom, y: (cy - top - view.y) / view.zoom };
  };
  
  const pieces = useMemo(() => Object.entries(canvas?.pieces ?? {}), [canvas?.pieces]);
  const pieceRects = useMemo(() => pieces.map(([, layout]) => effectiveRect(layout)), [pieces]);
  const bounds = useMemo(() => {
    if (!pieceRects.length) return null;
    const x0 = Math.min(...pieceRects.map((rect) => rect.x)), y0 = Math.min(...pieceRects.map((rect) => rect.y));
    return {
      x: x0,
      y: y0,
      w: Math.max(...pieceRects.map((rect) => rect.x + rect.w)) - x0,
      h: Math.max(...pieceRects.map((rect) => rect.y + rect.h)) - y0,
    };
  }, [pieceRects]);

  const fit = useCallback(() => {
    if (!bounds || !size.w || !size.h) return;
    const z = clamp(Math.min((size.w - 120) / bounds.w, (size.h - 160) / bounds.h), MIN_Z, 1.25);
    setView({ zoom: z, x: (size.w - bounds.w * z) / 2 - bounds.x * z, y: (size.h - bounds.h * z) / 2 - bounds.y * z });
  }, [bounds, size]);

  useEffect(() => {
    if (!canvas || !bounds || !size.w || !size.h || autoFitFolder.current === canvas.folder) return;
    autoFitFolder.current = canvas.folder;
    const persisted = canvas.view_state;
    const isDefaultView = persisted.pan_x === 0 && persisted.pan_y === 0 && (persisted.zoom || 1) === 1;
    const fits = bounds.x >= 0 && bounds.y >= 0 && bounds.x + bounds.w <= size.w && bounds.y + bounds.h <= size.h;
    if (isDefaultView && !fits) fit();
  }, [canvas?.folder, canvas?.view_state, bounds, size.w, size.h, fit]);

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
    setSelConn(null);
    setEditConn(null);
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
    if (e.target instanceof Element && e.target.closest("[data-piece],[data-label],[data-canvas-ui],[data-connection]")) return;
    setSelConn(null);
    setEditConn(null);
    // panning is done only by dragging with the middle mouse button
    if (e.button === 1) {
      e.preventDefault();
      setMenu(null);
      setPanning(true);
      const sx = e.clientX, sy = e.clientY, origin = view;
      const move = (event: PointerEvent) => setView((v) => ({ ...v, x: origin.x + event.clientX - sx, y: origin.y + event.clientY - sy }));
      const up = () => {
        window.removeEventListener("pointermove", move);
        window.removeEventListener("pointerup", up);
        window.removeEventListener("pointercancel", up);
        setPanning(false);
      };
      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", up);
      window.addEventListener("pointercancel", up);
    } else if (e.button === 2) {
      // right click on the empty background opens the canvas menu
      setMenu({ x: e.clientX, y: e.clientY });
    } else if (selection.length) useStructureStore.getState().setSelection([]);
  };

  // drag from a piece's side dot to another piece to create a connection
  const startLink = (from: string, side: Side, e: React.PointerEvent) => {
    setMenu(null);
    setSelConn(null);
    setEditConn(null);
    const world = (cx: number, cy: number) => {
      const r = surface.current?.getBoundingClientRect();
      const v = viewRef.current;
      return { x: (cx - (r?.left ?? 0) - v.x) / v.zoom, y: (cy - (r?.top ?? 0) - v.y) / v.zoom };
    };
    const hit = (cx: number, cy: number) => {
      const path = document.elementFromPoint(cx, cy)?.closest("[data-piece]")?.getAttribute("data-piece-path") ?? null;
      return path && path !== from ? path : null;
    };
    const state = (cx: number, cy: number) => ({ from, side, ...world(cx, cy), target: hit(cx, cy) });
    const move = (ev: PointerEvent) => setLinking(state(ev.clientX, ev.clientY));
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      setLinking(null);
    };
    const up = (ev: PointerEvent) => {
      const target = hit(ev.clientX, ev.clientY);
      stop();
      if (!target) return;
      const id = useStructureStore.getState().addConnection(from, target, "");
      if (id !== null) { setSelConn(id); setEditConn(id); }
    };
    const cancel = () => stop();
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", cancel);
    setLinking(state(e.clientX, e.clientY));
  };

  if (folder === null) return <EmptyState title="Select a folder to view its canvas" className="canvas-dots" />;
  if (folder === "") return <ProjectRootFiles />;

  const crumbs = segments(folder);

  return (
    <div className="flex h-full min-w-0 flex-col bg-bg">
      <div className="flex h-12 shrink-0 items-center justify-between border-b border-border px-5">
        <nav className="flex min-w-0 items-center gap-1.5 overflow-hidden text-[13px] text-muted" aria-label="Folder">
          <button type="button" onClick={() => void selectFolder("")} className="shrink-0 rounded px-1 hover:bg-hover hover:text-fg">project</button>
          {crumbs.map((crumb, index) => {
            const path = crumbs.slice(0, index + 1).join("/");
            const current = index === crumbs.length - 1;
            return (
              <span key={path} className="flex min-w-0 items-center gap-1.5">
                <ChevronRight size={12} className="shrink-0" />
                {current
                  ? <span aria-current="page" className="truncate font-semibold text-fg">{crumb}</span>
                  : <button type="button" onClick={() => void selectFolder(path)} className="truncate rounded px-1 hover:bg-hover hover:text-fg">{crumb}</button>}
              </span>
            );
          })}
        </nav>
        <div className="flex items-center gap-0.5">
          {loading && <Spinner className="mr-2" />}
        </div>
      </div>

      {!canvas ? (
        <div className="canvas-dots relative flex-1">{loading ? <div className="flex h-full items-center justify-center"><Spinner /></div> : <EmptyState title="Could not load this canvas" action={<Button variant="primary" onClick={() => void useStructureStore.getState().reloadCanvas()}>Retry</Button>} />}</div>
      ) : pieces.length === 0 ? (
        <div className="canvas-dots flex flex-1 flex-col items-center justify-center gap-2">
          <EmptyState title="Nothing on this canvas yet" action={<Button variant="primary" onClick={() => void ops.newFile(folder)}>+ New file</Button>} />
          <p className="text-xs text-muted">Drag Markdown files from the tree to add them to this canvas.</p>
        </div>
      ) : (
        <div
          ref={surface}
          className="canvas-dots relative flex-1 overflow-hidden"
          style={{ backgroundSize: `${24 * view.zoom}px ${24 * view.zoom}px`, backgroundPosition: `${view.x}px ${view.y}px`, cursor: panning ? "grabbing" : linking ? "crosshair" : "default" }}
          onPointerDown={onBgPointerDown}
          onContextMenu={(e) => { if (!(e.target instanceof Element) || !e.target.closest("[data-piece],[data-label],[data-connection]")) e.preventDefault(); }}
          onDoubleClick={(e) => { if (!(e.target instanceof Element) || !e.target.closest("[data-piece],[data-label],[data-canvas-ui],[data-connection]")) { setMenu(null); void createPieceAt(toWorld(e.clientX, e.clientY)); } }}
          onDragOver={(event) => {
            if (event.target instanceof Element && event.target.closest("[data-canvas-ui]")) return;
            if (event.dataTransfer.types.includes(CANVAS_DRAG_MIME)) event.preventDefault();
          }}
          onDrop={(event) => {
            if (event.target instanceof Element && event.target.closest("[data-canvas-ui]")) return;
            const path = event.dataTransfer.getData(CANVAS_DRAG_MIME);
            if (path) {
              event.preventDefault();
              const world = toWorld(event.clientX, event.clientY);
              void addExistingPiece(path, { x: Math.round(world.x - 130), y: Math.round(world.y - 19) });
            }
          }}
        >
          <div className="absolute left-0 top-0 origin-top-left" style={{ transform: `translate(${view.x}px, ${view.y}px) scale(${view.zoom})` }}>
            <svg className="pointer-events-none absolute left-0 top-0 overflow-visible" width="1" height="1" role="group" aria-label="Canvas connections">
              {canvas.connections.map((c) => {
                const a = rectOf(c.from), b = rectOf(c.to);
                return a && b ? <ConnectionArrow key={c.id} conn={c} a={a} b={b} styleKey={`${canvas.folder}:${c.id}`} selected={selConn === c.id} onSelect={setSelConn} onEdit={setEditConn} zoom={view.zoom} /> : null;
              })}
              {linking && (() => {
                const r = rectOf(linking.from);
                if (!r) return null;
                const p = sidePoint(r, linking.side);
                return <path d={`M${p.x},${p.y} L${linking.x},${linking.y}`} fill="none" stroke="var(--accent)" strokeWidth={1.5 / view.zoom} strokeDasharray={`${5 / view.zoom} ${4 / view.zoom}`} strokeLinecap="round" />;
              })()}
            </svg>

            <DndContext sensors={sensors} onDragStart={onDragStart} onDragMove={onDragMove} onDragEnd={onDragEnd} onDragCancel={() => setLive(null)}>
              {pieces.map(([path, layout]) => (
                <Piece
                  key={path} path={path} layout={layout} zoom={view.zoom} selected={selection.includes(path)}
                  excerpt={excerpts[path]} color={pieceColors[path]} unversioned={unversioned.has(path)}
                  offset={offsetFor(path)} onSelect={onSelect}
                  linking={linking !== null} linkTarget={linking?.target === path} onConnectStart={startLink}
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

          {menu && (
            <div
              data-canvas-ui
              data-context-menu
              role="menu"
              className="fixed z-50 min-w-[160px] rounded-card border border-border bg-card p-1 text-[13px] shadow-md"
              style={{ left: Math.min(menu.x, window.innerWidth - 176), top: Math.min(menu.y, window.innerHeight - 120) }}
              onPointerDown={(event) => event.stopPropagation()}
              onDoubleClick={(event) => event.stopPropagation()}
            >
              {([
                !loading && { label: "Add piece", run: () => void createPieceAt(toWorld(menu.x, menu.y)) },
                { label: "Fit to screen", run: fit },
                { label: "Reload canvas", run: () => void useStructureStore.getState().reloadCanvas() },
              ] as const).map((item) => item && (
                <button
                  key={item.label}
                  type="button"
                  role="menuitem"
                  className="block w-full rounded px-2.5 py-1.5 text-left hover:bg-hover"
                  onClick={() => { setMenu(null); item.run(); }}
                >
                  {item.label}
                </button>
              ))}
            </div>
          )}
          <MiniMap
            bounds={bounds}
            pieces={pieceRects}
            view={view}
            size={size}
            onNavigate={(x, y) => setView((current) => ({ ...current, x: size.w / 2 - x * current.zoom, y: size.h / 2 - y * current.zoom }))}
          />
          <CanvasToolbar
            zoom={view.zoom}
            canZoomIn={view.zoom < MAX_Z - 0.001}
            canZoomOut={view.zoom > MIN_Z + 0.001}
            onZoom={(factor) => zoomAt(size.w / 2, size.h / 2, factor)}
            onFit={fit}
            onResetZoom={() => zoomAt(size.w / 2, size.h / 2, 1 / view.zoom)}
          />
        </div>
      )}
    </div>
  );
}

/** Shown only when the content does not fit the viewport; clicking recenters the canvas. */
function MiniMap({
  bounds,
  pieces,
  view,
  size,
  onNavigate,
}: {
  bounds: Rect | null;
  pieces: Rect[];
  view: { x: number; y: number; zoom: number };
  size: { w: number; h: number };
  onNavigate: (worldX: number, worldY: number) => void;
}) {
  if (!bounds || !size.w) return null;
  const vp = { x: -view.x / view.zoom, y: -view.y / view.zoom, w: size.w / view.zoom, h: size.h / view.zoom };
  const inside = bounds.x >= vp.x && bounds.y >= vp.y && bounds.x + bounds.w <= vp.x + vp.w && bounds.y + bounds.h <= vp.y + vp.h;
  if (inside) return null;
  const ux = Math.min(bounds.x, vp.x), uy = Math.min(bounds.y, vp.y);
  const uw = Math.max(bounds.x + bounds.w, vp.x + vp.w) - ux, uh = Math.max(bounds.y + bounds.h, vp.y + vp.h) - uy;
  const W = 168, H = 108, k = Math.min(W / uw, H / uh);
  const navigateTo = (clientX: number, clientY: number, rect: DOMRect) => {
    const x = (clientX - rect.left) * (W / rect.width);
    const y = (clientY - rect.top) * (H / rect.height);
    onNavigate(
      Math.max(ux, Math.min(ux + uw, ux + x / k)),
      Math.max(uy, Math.min(uy + uh, uy + y / k)),
    );
  };
  return (
    <svg
      data-canvas-ui
      width={W}
      height={H}
      role="button"
      tabIndex={0}
      aria-label="Canvas minimap. Click to center the view."
      onPointerDown={(event) => event.stopPropagation()}
      onDoubleClick={(event) => event.stopPropagation()}
      onClick={(event) => { event.stopPropagation(); navigateTo(event.clientX, event.clientY, event.currentTarget.getBoundingClientRect()); }}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          event.stopPropagation();
          onNavigate(bounds.x + bounds.w / 2, bounds.y + bounds.h / 2);
        }
      }}
      className="absolute bottom-16 right-6 cursor-crosshair rounded-card border border-border bg-card/90 shadow-sm outline-none focus-visible:ring-2 focus-visible:ring-accent"
    >
      <rect x="0" y="0" width={W} height={H} fill="transparent" pointerEvents="all" />
      {pieces.map((rect, index) => <rect key={index} x={(rect.x - ux) * k} y={(rect.y - uy) * k} width={Math.max(2, rect.w * k)} height={Math.max(2, rect.h * k)} fill="var(--faint)" opacity=".6" rx="1" />)}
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
