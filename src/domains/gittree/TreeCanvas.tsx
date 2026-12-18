import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { AlertTriangle, Loader2 } from "lucide-react";
import { toast } from "sonner";
import { useGitTreeStore, isViewed } from "@/state";
import { cn } from "@/lib/utils";
import {
  centerOn, clampView, initialView, intersects, keepAnchor, nextLod, nodeBox, toScreen, toWorld, visibleWorld, wheelZoom, zoomAt,
  BUTTON_STEP, type Lod, type Size, type View,
} from "./camera";
import { arrowHead, DX, DY, hierarchyEdge, renameEdge, type Bounds } from "./layout";
import { ancestorsOf, isExpanded, stepChange as nextChange, visibleRepresentative } from "./model";
import { openNodeDiff } from "./actions";
import { TreeMinimap } from "./TreeMinimap";
import { TreeNodeCard, type NodeHandlers } from "./TreeNodeCard";
import { useTreeView } from "./useTreeView";

/** Read-only horizontal tree: pan, zoom, keyboard navigation, theme-aware edges. */
export function TreeCanvas() {
  const { model, vis, layout, forced, changeOrder, canvas } = useTreeView();
  const store = useGitTreeStore;
  const view = useGitTreeStore((s) => s.view);
  const selected = useGitTreeStore((s) => s.selected);
  const focused = useGitTreeStore((s) => s.focused);
  const explicit = useGitTreeStore((s) => s.expanded);
  const viewedMap = useGitTreeStore((s) => s.viewed);
  const showRenames = useGitTreeStore((s) => s.renameRelations);
  const stale = useGitTreeStore((s) => s.stale);
  const loading = useGitTreeStore((s) => s.loading);

  const box = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState<Size>({ w: 0, h: 0 });
  const [hovered, setHovered] = useState<string | null>(null);
  const [hasFocus, setHasFocus] = useState(false);
  const lodRef = useRef<Lod>("full");
  const prevLayout = useRef(layout);
  const drag = useRef<{ x: number; y: number; moved: boolean; id: number } | null>(null);
  const suppressClick = useRef(false);

  const bounds: Bounds | null = layout?.bounds ?? null;

  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setSize({ w: el.clientWidth, h: el.clientHeight }));
    ro.observe(el);
    setSize({ w: el.clientWidth, h: el.clientHeight });
    return () => ro.disconnect();
  }, []);

  const setView = useCallback((v: View) => store.getState().setView(v), [store]);

  // First view: default zoom, root at the top-left.
  useLayoutEffect(() => {
    if (!view && bounds && size.w > 0) setView(initialView(bounds, size));
  }, [view, bounds, size, setView]);

  // The layout changed (filters, expansion, refresh, another comparison): hold the view still around an anchor.
  useLayoutEffect(() => {
    const prev = prevLayout.current;
    prevLayout.current = layout;
    if (!layout || !prev || prev === layout || !view || size.w === 0 || !model) return;
    const { view: next } = keepAnchor(view, size, prev, layout, selected, (id) => model.nodes.get(id)?.parent ?? null);
    const clamped = clampView(next, size, layout.bounds);
    if (clamped.x !== view.x || clamped.y !== view.y) setView(clamped);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [layout]);

  // A selected item that no longer exists in the comparison is dropped, and the user is told.
  useEffect(() => {
    if (model && selected !== null && !model.nodes.has(selected)) {
      store.getState().select(null);
      store.getState().setNotice(`“${selected}” is not part of this comparison any more, so the selection was cleared.`);
    }
  }, [model, selected, store]);

  const center = useCallback((path: string) => {
    const s = store.getState();
    const v = s.view;
    if (!model || !layout || !v || size.w === 0) return;
    s.openPath(ancestorsOf(model, path));
    // The node may only exist after the expansion above: look it up on the next frame's layout.
    requestAnimationFrame(() => {
      const l = prevLayout.current;
      const p = l?.placed.get(path);
      const cur = store.getState().view;
      if (p && cur && l) setView(centerOn(cur, p, size, l.bounds));
    });
  }, [model, layout, size, setView, store]);

  const zoomBy = useCallback((factor: number) => {
    const v = store.getState().view;
    if (!v || !bounds) return;
    setView(zoomAt(v, { x: size.w / 2, y: size.h / 2 }, v.zoom * factor, size, bounds));
  }, [bounds, size, setView, store]);

  useEffect(() => {
    canvas.current = { center, zoomBy };
    return () => { canvas.current = null; };
  }, [canvas, center, zoomBy]);

  // Wheel: plain scroll pans, Ctrl/Cmd + scroll (or a pinch) zooms, like the structure canvas.
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      const v = store.getState().view;
      if (!v || !bounds) return;
      e.preventDefault();
      const scale = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? size.h : 1;
      if (e.ctrlKey || e.metaKey) {
        const r = el.getBoundingClientRect();
        setView(zoomAt(v, { x: e.clientX - r.left, y: e.clientY - r.top }, wheelZoom(v.zoom, e.deltaY * scale), size, bounds));
      } else {
        setView(clampView({ ...v, x: v.x - e.deltaX * scale, y: v.y - e.deltaY * scale }, size, bounds));
      }
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [bounds, size, setView, store]);

  const handlers = useMemo<NodeHandlers>(() => ({
    select: (path) => { if (suppressClick.current) { suppressClick.current = false; return; } store.getState().select(path); box.current?.focus({ preventScroll: true }); },
    toggle: (path) => { if (path !== "") store.getState().toggle(path); },
    open: (node) => { openNodeDiff(node); },
    center: (path) => center(path),
    setViewed: (node, v) => store.getState().setViewed(node.path, v && node.change ? node.change.fingerprint : null),
    hover: setHovered,
  }), [center, store]);

  const reveal = useCallback((path: string) => {
    const s = store.getState();
    if (!model) return;
    s.openPath(ancestorsOf(model, path));
    s.select(path);
    const l = prevLayout.current;
    const p = l?.placed.get(path);
    const v = s.view;
    if (p && v && l) {
      const sc = toScreen(v, p);
      if (sc.x < 0 || sc.y < 0 || sc.x > size.w || sc.y > size.h) setView(centerOn(v, p, size, l.bounds));
    } else center(path);
  }, [model, size, setView, store, center]);

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (!model || !layout || !view || e.altKey) return;
    const target = e.target as HTMLElement;
    if (target.closest("input, textarea, select, [role='menu'], [contenteditable='true']")) return;
    const s = store.getState();
    const current = focused ?? selected ?? model.root;
    const node = model.nodes.get(current) ?? model.nodes.get(model.root)!;
    const order = layout.order;
    const at = Math.max(0, order.indexOf(node.path));
    const go = (path: string | undefined) => { if (path !== undefined) reveal(path); };
    const stepChange = (dir: 1 | -1) => {
      const next = nextChange(model, changeOrder, selected, dir);
      if (next) reveal(next);
    };
    let handled = true;
    switch (e.key) {
      case "ArrowDown": go(order[Math.min(order.length - 1, at + 1)]); break;
      case "ArrowUp": go(order[Math.max(0, at - 1)]); break;
      case "ArrowRight":
        if (node.kind === "dir" && !open(node)) s.toggle(node.path, true);
        else go(firstChild(node.path));
        break;
      case "ArrowLeft":
        if (node.kind === "dir" && node.path !== "" && open(node)) s.toggle(node.path, false);
        else if (node.parent !== null) go(node.parent);
        break;
      case "Enter":
        if (node.kind === "dir" && !node.replacement?.fileChange) { if (node.path !== "") s.toggle(node.path); } else openNodeDiff(node);
        break;
      case " ": if (node.kind === "dir" && node.path !== "") s.toggle(node.path); break;
      case "Escape":
        // One thing at a time: the search first, the selection after.
        if (s.query !== "") s.setQuery(""); else if (s.selected !== null) s.select(null);
        break;
      case "+": case "=": zoomBy(BUTTON_STEP); break;
      case "-": case "_": zoomBy(1 / BUTTON_STEP); break;
      default:
        if (e.ctrlKey || e.metaKey) { handled = false; break; }
        if (e.key === "n" || e.key === "N") stepChange(1);
        else if (e.key === "p" || e.key === "P") stepChange(-1);
        else if (e.key === "c" || e.key === "C") { if (s.selected) center(s.selected); }
        else handled = false;
    }
    if (handled) e.preventDefault();
  };

  const open = (node: import("./model").GNode) => isExpanded(node, explicit, forced);
  const firstChild = (path: string) => model?.nodes.get(path)?.children.find((c) => layout?.placed.has(c));

  const onPointerDown = (e: React.PointerEvent) => {
    if (e.button !== 0 || (e.target as HTMLElement).closest("[data-canvas-ui], button, [role='menu']")) return;
    drag.current = { x: e.clientX, y: e.clientY, moved: false, id: e.pointerId };
  };
  const onPointerMove = (e: React.PointerEvent) => {
    const d = drag.current;
    const v = store.getState().view;
    if (!d || !v || !bounds) return;
    const dx = e.clientX - d.x, dy = e.clientY - d.y;
    if (!d.moved && Math.hypot(dx, dy) < 4) return;
    if (!d.moved) { d.moved = true; box.current?.setPointerCapture(d.id); }
    d.x = e.clientX; d.y = e.clientY;
    setView(clampView({ ...v, x: v.x + dx, y: v.y + dy }, size, bounds));
  };
  const onPointerUp = () => {
    if (drag.current?.moved) suppressClick.current = true;
    drag.current = null;
    setTimeout(() => { suppressClick.current = false; }, 0);
  };

  // ---- what is on screen --------------------------------------------------------------------
  const zoom = view?.zoom ?? 1;
  const lod = (lodRef.current = nextLod(lodRef.current, zoom));
  const win = view && size.w > 0 ? visibleWorld(view, size, DX, DY) : null;

  const scene = useMemo(() => {
    if (!layout || !model || !win) return null;
    const nodes: { id: string; index: number }[] = [];
    const edges: { key: string; d: string; head: string }[] = [];
    layout.order.forEach((id, index) => {
      const p = layout.placed.get(id)!;
      if (intersects(nodeBox(p), win)) nodes.push({ id, index });
      if (p.parent) {
        const parent = layout.placed.get(p.parent)!;
        const e = hierarchyEdge(parent, p);
        const eb = { minX: parent.x, maxX: p.x, minY: Math.min(parent.y, p.y), maxY: Math.max(parent.y, p.y) };
        if (intersects(eb, win)) edges.push({ key: `h:${id}`, d: e.d, head: arrowHead(e.end, e.angle, zoom) });
      }
    });
    return { nodes, edges };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [layout, model, win?.minX, win?.minY, win?.maxX, win?.maxY, zoom]);

  const relations = useMemo(() => {
    if (!layout || !model || !showRenames) return { edges: [] as { key: string; d: string; head: string; from: string; to: string; same: boolean; box: Bounds }[], hidden: new Map<string, number>() };
    const shown = new Set(layout.placed.keys());
    const edges = [];
    const hidden = new Map<string, number>();
    for (const r of model.renames) {
      const a = visibleRepresentative(model, r.from, shown);
      const b = visibleRepresentative(model, r.to, shown);
      if (!a || !b) continue;
      if (a === b) { if (a !== r.from) hidden.set(a, (hidden.get(a) ?? 0) + 1); continue; }
      if (a !== r.from) hidden.set(a, (hidden.get(a) ?? 0) + 1);
      if (b !== r.to) hidden.set(b, (hidden.get(b) ?? 0) + 1);
      const pa = layout.placed.get(a)!, pb = layout.placed.get(b)!;
      const e = renameEdge(pa, pb);
      edges.push({ key: `r:${r.from}>${r.to}`, d: e.d, head: arrowHead(e.end, e.angle, zoom), from: r.from, to: r.to, same: pa.x === pb.x, box: e.box });
    }
    return { edges, hidden };
  }, [layout, model, showRenames, zoom]);

  if (!model || !layout || !vis) return null;

  const focusedId = focused ?? selected;
  const activeIndex = focusedId ? layout.order.indexOf(focusedId) : -1;
  const dots = 24 * zoom;

  return (
    <div
      ref={box}
      role="tree"
      aria-label="Repository tree"
      aria-activedescendant={activeIndex >= 0 ? `gt-node-${activeIndex}` : undefined}
      tabIndex={0}
      onKeyDown={onKeyDown}
      onFocus={() => setHasFocus(true)}
      onBlur={() => setHasFocus(false)}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
      className="canvas-dots relative h-full min-h-0 flex-1 touch-none select-none overflow-hidden bg-canvas outline-none"
      style={view ? { backgroundSize: `${dots}px ${dots}px`, backgroundPosition: `${view.x}px ${view.y}px` } : undefined}
    >
      {view && scene && (
        <div className="absolute left-0 top-0 origin-top-left" style={{ transform: `translate(${view.x}px, ${view.y}px) scale(${view.zoom})` }}>
          <svg className="pointer-events-none absolute left-0 top-0 overflow-visible" width={1} height={1} aria-hidden>
            <g fill="none" strokeWidth={1.4 / view.zoom} strokeLinecap="round" style={{ stroke: "var(--edge)" }}>
              {scene.edges.map((e) => (<g key={e.key}><path d={e.d} /><path d={e.head} /></g>))}
            </g>
            <g fill="none" strokeWidth={1.6 / view.zoom} strokeLinecap="round" strokeDasharray={`${6 / view.zoom} ${5 / view.zoom}`} style={{ stroke: "var(--warning)" }}>
              {relations.edges.filter((e) => e.same || intersects(e.box, win!)).map((e) => {
                const hot = [hovered, selected].some((h) => h !== null && (h === e.from || h === e.to));
                return <g key={e.key} opacity={e.same ? 0.85 : hot ? 1 : 0.35}><path d={e.d} /><path d={e.head} strokeDasharray="none" /></g>;
              })}
            </g>
          </svg>
          {scene.nodes.map(({ id, index }) => {
            const p = layout.placed.get(id)!;
            const node = model.nodes.get(id)!;
            return (
              <TreeNodeCard
                key={id}
                node={node} x={p.x} y={p.y} index={index} lod={lod} zoom={view.zoom}
                selected={selected === id}
                focused={hasFocus && focused === id}
                matched={vis.matches.has(id)}
                viewed={!!node.change && isViewed(viewedMap, id, node.change.fingerprint)}
                expanded={isExpanded(node, explicit, forced)}
                hasKids={node.children.some((c) => vis.included.has(c))}
                hiddenRelations={relations.hidden.get(id) ?? 0}
                handlers={handlers}
              />
            );
          })}
        </div>
      )}

      {stale && (
        <div data-canvas-ui className="pointer-events-none absolute inset-x-0 top-3 z-10 flex justify-center">
          <StaleBanner />
        </div>
      )}
      {loading && model && (
        <div data-canvas-ui className="absolute left-3 top-3 z-10 flex items-center gap-1.5 rounded-card border border-border bg-card px-2 py-1 text-[11px] text-muted" role="status">
          <Loader2 size={12} className="animate-spin" /> Updating…
        </div>
      )}
      {view && <TreeMinimap layout={layout} model={model} view={view} size={size} bounds={layout.bounds} onView={(v) => setView(v)} onZoom={zoomBy} />}
      <span className="sr-only" aria-live="polite">{selected ? `Selected ${selected || "root"}` : ""}</span>
    </div>
  );
}

function StaleBanner() {
  const invalid = useGitTreeStore((s) => s.invalid);
  const error = useGitTreeStore((s) => s.error);
  const base = useGitTreeStore((s) => s.base);
  const target = useGitTreeStore((s) => s.target);
  const dataKey = useGitTreeStore((s) => s.dataKey);
  const bad = invalid === "base" ? `Base “${base}”` : invalid === "target" ? `Target “${target}”` : null;
  return (
    <div role="status" className={cn("tone-warning tone-chip pointer-events-auto flex max-w-[min(560px,90%)] items-start gap-2 rounded-card px-3 py-2 text-xs shadow-sm")}>
      <AlertTriangle size={14} className="mt-0.5 shrink-0" />
      <div className="min-w-0">
        <p className="font-semibold">Stale · this tree does not match the requested comparison</p>
        <p className="mt-0.5 break-words">
          {bad ? `${bad} is not valid. ` : ""}{error ? `${error} ` : ""}
          <span className="opacity-80">Showing the last valid comparison{dataKey ? ` (${dataKey.split("|").slice(0, 2).join(" → ")})` : ""}.</span>
        </p>
      </div>
    </div>
  );
}

export { toWorld, toast };
