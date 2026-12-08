import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { DndContext, PointerSensor, useSensor, useSensors, type DragEndEvent, type DragMoveEvent, type DragStartEvent } from "@dnd-kit/core";
import { ChevronRight, FileUp, ImagePlus } from "lucide-react";
import { useProjectStore, useStructureStore, useUiConfigStore } from "@/state";
import { useCanvasActions, useFileOps, useImport, useOpenFile, useSelectFolder, useUnversioned } from "@/hooks";
import { listenFileDrop } from "@/platform/fileDrop";
import { Button } from "@/shared/ui/button";
import { EmptyState, Spinner } from "@/shared/ui/misc";
import { clamp } from "@/lib/utils";
import { basename, dirname, join, segments } from "@/lib/paths";
import { Piece } from "./Piece";
import { ConnectionArrow, ConnectionLabel } from "./Connection";
import { CanvasNavigator } from "./CanvasNavigator";
import { canDropPathInto, setTreeDropHover, treeFolderAt } from "./treeDrop";
import { effectiveRect, MAX_Z, MIN_Z, sidePoint, type Rect, type Side } from "./geometry";

export const CANVAS_DRAG_MIME = "application/x-mosaic-path";

export function Canvas() {
  const folder = useStructureStore((s) => s.selectedFolder);
  const canvas = useStructureStore((s) => s.canvas);
  const edgeResolutions = useStructureStore((s) => s.edgeResolutions);
  const projectTree = useProjectStore((s) => s.tree);
  const loading = useStructureStore((s) => s.canvasLoading);
  const selection = useStructureStore((s) => s.selection);
  const excerpts = useStructureStore((s) => s.excerpts);
  const pieceColors = useUiConfigStore((s) => s.pieceColors);
  const unversioned = useUnversioned();
  const openFile = useOpenFile();
  const selectFolder = useSelectFolder();
  const ops = useFileOps();
  const { createPieceAt, addExistingPiece } = useCanvasActions();
  const { importImages, importMarkdown, importDropped } = useImport();

  const surface = useRef<HTMLDivElement>(null);
  const [view, setView] = useState({ x: 0, y: 0, zoom: 1 });
  const [size, setSize] = useState({ w: 0, h: 0 });
  const [live, setLive] = useState<{ path: string; dx: number; dy: number } | null>(null);
  const [selConn, setSelConn] = useState<number | null>(null);
  const [editConn, setEditConn] = useState<number | null>(null);
  const [panning, setPanning] = useState(false);
  const [linking, setLinking] = useState<{ from: string; side: Side; x: number; y: number; target: string | null } | null>(null);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const [dropActive, setDropActive] = useState(false);
  const emptySurface = useRef<HTMLDivElement>(null);
  const dropping = useRef(false);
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
    const rect = (surface.current ?? emptySurface.current)?.getBoundingClientRect();
    const left = rect?.left ?? 0;
    const top = rect?.top ?? 0;
    return { x: (cx - left - view.x) / view.zoom, y: (cy - top - view.y) / view.zoom };
  };

  // Files dragged in from the operating system. The webview reports them itself (not as HTML drag events).
  const osDrop = useRef({ toWorld, importDropped });
  osDrop.current = { toWorld, importDropped };
  useEffect(() => {
    let off: (() => void) | undefined;
    let alive = true;
    const overCanvas = (x: number, y: number) => document.elementFromPoint(x, y)?.closest("[data-canvas-drop]") != null;
    void listenFileDrop((event) => {
      if (event.type === "leave") { setDropActive(false); return; }
      const over = overCanvas(event.x, event.y);
      if (event.type !== "drop") { setDropActive(over); return; }
      setDropActive(false);
      if (over && event.paths.length > 0) {
        const world = osDrop.current.toWorld(event.x, event.y);
        void osDrop.current.importDropped(event.paths, { x: Math.round(world.x - 130), y: Math.round(world.y - 19) });
      }
    }).then((unlisten) => { if (alive) off = unlisten; else unlisten(); }).catch(() => { /* not running inside the app shell */ });
    return () => { alive = false; off?.(); };
  }, []);
  
  const pieces = useMemo(() => Object.entries(canvas?.pieces ?? {}), [canvas?.pieces]);
  const entryKinds = useMemo(() => new Map(projectTree.map((entry) => [entry.path, entry.kind])), [projectTree]);
  const edgeResolutionById = useMemo(
    () => new Map(edgeResolutions.map((resolution) => [resolution.connection_id, resolution])),
    [edgeResolutions],
  );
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
    else { s.setSelection([path]); if (entryKinds.get(path) === "File") void openFile(path); }
  };

  const onDragStart = (e: DragStartEvent) => {
    const id = String(e.active.id);
    if (!selection.includes(id)) useStructureStore.getState().setSelection([id]);
  };
  /** Screen position of the pointer for a dnd-kit event (start position + accumulated delta). */
  const pointerOf = (e: DragMoveEvent | DragEndEvent) => {
    const start = e.activatorEvent as Partial<PointerEvent>;
    return typeof start.clientX === "number" && typeof start.clientY === "number"
      ? { x: start.clientX + e.delta.x, y: start.clientY + e.delta.y }
      : null;
  };
  const dragGroup = (id: string) => (selection.includes(id) ? selection : [id]);
  const movable = (paths: string[], dest: string) => paths.filter((p) => canDropPathInto(p, entryKinds.get(p) === "Dir", dest));
  /** Pieces dropped on a tree folder are moved into that folder (and leave this canvas). */
  const moveToFolder = async (paths: string[], dest: string) => {
    for (const p of movable(paths, dest)) {
      try { await ops.move(p, join(dest, basename(p))); } catch { break; } // ops.move reports its own errors
    }
  };
  const onDragMove = (e: DragMoveEvent) => {
    setLive({ path: String(e.active.id), dx: e.delta.x / view.zoom, dy: e.delta.y / view.zoom });
    const p = pointerOf(e);
    const dest = p ? treeFolderAt(p.x, p.y) : null;
    setTreeDropHover(dest !== null && movable(dragGroup(String(e.active.id)), dest).length > 0 ? dest : null);
  };
  const onDragEnd = (e: DragEndEvent) => {
    const id = String(e.active.id);
    const dx = e.delta.x / view.zoom, dy = e.delta.y / view.zoom;
    const group = selection.includes(id) ? selection : [id];
    const s = useStructureStore.getState();
    const point = pointerOf(e);
    const dest = point ? treeFolderAt(point.x, point.y) : null;
    setTreeDropHover(null);
    if (dest !== null) {
      // released over the folder tree: move instead of repositioning (the piece snaps back if the move is not allowed)
      setLive(null);
      justDragged.current = true;
      setTimeout(() => { justDragged.current = false; }, 60);
      void moveToFolder(group, dest);
      return;
    }
    for (const p of group) {
      const l = s.canvas?.pieces[p];
      if (!l) continue;
      const nx = Math.round(l.x + dx), ny = Math.round(l.y + dy);
      if (nx !== l.x || ny !== l.y) s.updatePiece(p, { x: nx, y: ny });
    }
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

  /**
   * Something dragged from the tree was dropped on this canvas. If it lives in another folder it is
   * moved into this canvas's folder first, then placed where it was dropped.
   */
  const placeFromTree = async (path: string, position: { x: number; y: number }) => {
    if (folder === null || dropping.current) return;
    dropping.current = true;
    try {
      let target = path;
      if (dirname(path) !== folder) {
        const isDir = entryKinds.get(path) === "Dir";
        // never move a folder into itself or into one of its own descendants
        if (path === folder || (isDir && folder.startsWith(`${path}/`))) return;
        target = join(folder, basename(path));
        try { await ops.move(path, target); } catch { return; } // ops.move reports its own errors
      }
      const store = useStructureStore.getState();
      if (store.canvas?.pieces[target]) store.updatePiece(target, position); // the move already created the piece
      else await addExistingPiece(target, position);
    } finally {
      dropping.current = false;
    }
  };

  // shared by the populated canvas and the empty-state placeholder
  const dropProps = {
    onDragOver: (event: React.DragEvent) => {
      if (event.target instanceof Element && event.target.closest("[data-canvas-ui]")) return;
      if (!event.dataTransfer.types.includes(CANVAS_DRAG_MIME)) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = "move";
      setDropActive(true);
    },
    onDragLeave: (event: React.DragEvent) => {
      if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setDropActive(false);
    },
    onDrop: (event: React.DragEvent) => {
      setDropActive(false);
      if (event.target instanceof Element && event.target.closest("[data-canvas-ui]")) return;
      const path = event.dataTransfer.getData(CANVAS_DRAG_MIME);
      if (!path) return;
      event.preventDefault();
      const world = toWorld(event.clientX, event.clientY);
      void placeFromTree(path, { x: Math.round(world.x - 130), y: Math.round(world.y - 19) });
    },
  };

  if (folder === null) return <EmptyState title="Select a folder to view its canvas" className="canvas-dots" />;

  const crumbs = segments(folder);

  return (
    <div className="flex h-full min-w-0 flex-col bg-bg">
      <div className="flex h-12 shrink-0 items-center justify-between border-b border-border px-5">
        <nav className="flex min-w-0 items-center gap-1.5 overflow-hidden text-[13px] text-muted" aria-label="Folder">
          {crumbs.length === 0
            ? <span aria-current="page" className="shrink-0 px-1 font-semibold text-fg">project</span>
            : <button type="button" onClick={() => void selectFolder("")} className="shrink-0 rounded px-1 hover:bg-hover hover:text-fg">project</button>}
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
          <button type="button" onClick={() => void importImages()} title="Import images (PNG, JPG, WebP, GIF) into this folder" className="flex h-8 items-center gap-1.5 rounded px-2 text-xs text-muted hover:bg-hover hover:text-fg"><ImagePlus size={14} />Images</button>
          <button type="button" onClick={() => void importMarkdown()} title="Import Markdown files into this folder" className="flex h-8 items-center gap-1.5 rounded px-2 text-xs text-muted hover:bg-hover hover:text-fg"><FileUp size={14} />Markdown</button>
        </div>
      </div>

      {!canvas ? (
        <div className="canvas-dots relative flex-1">{loading ? <div className="flex h-full items-center justify-center"><Spinner /></div> : <EmptyState title="Could not load this canvas" action={<Button variant="primary" onClick={() => void useStructureStore.getState().reloadCanvas()}>Retry</Button>} />}</div>
      ) : pieces.length === 0 ? (
        <div ref={emptySurface} data-canvas-drop {...dropProps} className={`canvas-dots flex flex-1 flex-col items-center justify-center gap-2 ${dropActive ? "ring-2 ring-inset ring-accent" : ""}`}>
          <EmptyState title="Nothing on this canvas yet" action={<Button variant="primary" onClick={() => void ops.newFile(folder)}>+ New file</Button>} />
          <p className="text-xs text-muted">Drag Markdown files or non-empty directories from the tree to move them into this folder and add them here.</p>
          <p className="text-xs text-muted">Or import images and Markdown files from your computer with the buttons above, or drop them here.</p>
        </div>
      ) : (
        <div
          ref={surface}
          data-canvas-drop
          className={`canvas-dots relative flex-1 overflow-hidden ${dropActive ? "ring-2 ring-inset ring-accent" : ""}`}
          style={{ backgroundSize: `${24 * view.zoom}px ${24 * view.zoom}px`, backgroundPosition: `${view.x}px ${view.y}px`, cursor: panning ? "grabbing" : linking ? "crosshair" : "default" }}
          onPointerDown={onBgPointerDown}
          onContextMenu={(e) => { if (!(e.target instanceof Element) || !e.target.closest("[data-piece],[data-label],[data-connection]")) e.preventDefault(); }}
          onDoubleClick={(e) => { if (!(e.target instanceof Element) || !e.target.closest("[data-piece],[data-label],[data-canvas-ui],[data-connection]")) { setMenu(null); void createPieceAt(toWorld(e.clientX, e.clientY)); } }}
          {...dropProps}
        >
          <div className="absolute left-0 top-0 origin-top-left" style={{ transform: `translate(${view.x}px, ${view.y}px) scale(${view.zoom})` }}>
            <svg className="pointer-events-none absolute left-0 top-0 overflow-visible" width="1" height="1" role="group" aria-label="Canvas connections">
              {canvas.connections.map((c) => {
                const a = rectOf(c.from), b = rectOf(c.to);
                return a && b ? (
                  <ConnectionArrow
                    key={c.id}
                    conn={c}
                    a={a}
                    b={b}
                    styleKey={`${canvas.folder}:${c.id}`}
                    selected={selConn === c.id}
                    overridden={edgeResolutionById.get(c.id)?.status === "overridden"}
                    overrideReason={edgeResolutionById.get(c.id)?.reason}
                    muted={canvas.pieces[c.from]?.ignored === true || canvas.pieces[c.to]?.ignored === true}
                    onSelect={setSelConn}
                    onEdit={setEditConn}
                    zoom={view.zoom}
                  />
                ) : null;
              })}
              {linking && (() => {
                const r = rectOf(linking.from);
                if (!r) return null;
                const p = sidePoint(r, linking.side);
                return <path d={`M${p.x},${p.y} L${linking.x},${linking.y}`} fill="none" stroke="var(--accent)" strokeWidth={1.5 / view.zoom} strokeDasharray={`${5 / view.zoom} ${4 / view.zoom}`} strokeLinecap="round" />;
              })()}
            </svg>

            <DndContext sensors={sensors} onDragStart={onDragStart} onDragMove={onDragMove} onDragEnd={onDragEnd} onDragCancel={() => { setLive(null); setTreeDropHover(null); }}>
              {pieces.map(([path, layout]) => (
                <Piece
                  key={path}
                  path={path}
                  isDirectory={entryKinds.get(path) === "Dir"}
                  layout={layout}
                  zoom={view.zoom}
                  selected={selection.includes(path)}
                  excerpt={excerpts[path]}
                  color={pieceColors[path]}
                  unversioned={unversioned.has(path)}
                  offset={offsetFor(path)}
                  onSelect={onSelect}
                  onOpenDirectory={(directory) => void selectFolder(directory)}
                  linking={linking !== null}
                  linkTarget={linking?.target === path}
                  onConnectStart={startLink}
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
          <CanvasNavigator
            bounds={bounds}
            pieces={pieceRects}
            view={view}
            size={size}
            canZoomIn={view.zoom < MAX_Z - 0.001}
            canZoomOut={view.zoom > MIN_Z + 0.001}
            onNavigate={(x, y) => setView((current) => ({ ...current, x: size.w / 2 - x * current.zoom, y: size.h / 2 - y * current.zoom }))}
            onZoom={(factor) => zoomAt(size.w / 2, size.h / 2, factor)}
          />
        </div>
      )}
    </div>
  );
}
