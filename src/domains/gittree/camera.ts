import { MAX_Z, MIN_Z } from "@/domains/structure/geometry";
import { H, W, type Bounds, type Layout } from "./layout";

export interface View { x: number; y: number; zoom: number }
export interface Size { w: number; h: number }
export const MARGIN = 48;
export const DEFAULT_ZOOM = 1;
export const BUTTON_STEP = 1.2;

const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
export const clampZoom = (z: number) => clamp(z, MIN_Z, MAX_Z);

/** `t ∈ [m − z·Bmax, V − m − z·Bmin]` per axis, so the tree can never be lost off screen. */
export function clampView(v: View, size: Size, b: Bounds): View {
  const axis = (t: number, vmax: number, lo: number, hi: number) => {
    const min = MARGIN - v.zoom * hi;
    const max = vmax - MARGIN - v.zoom * lo;
    return min > max ? (min + max) / 2 : clamp(t, min, max);
  };
  return { zoom: v.zoom, x: axis(v.x, size.w, b.minX, b.maxX), y: axis(v.y, size.h, b.minY, b.maxY) };
}

/** Initial view: default zoom with the root at the top-left corner. */
export const initialView = (b: Bounds, size: Size): View =>
  clampView({ zoom: DEFAULT_ZOOM, x: MARGIN - DEFAULT_ZOOM * b.minX, y: MARGIN - DEFAULT_ZOOM * b.minY }, size, b);

/** Zoom keeping the world point under screen point `p` fixed (clamp first, then solve for t). */
export function zoomAt(v: View, p: { x: number; y: number }, requested: number, size: Size, b: Bounds): View {
  const z = clampZoom(requested);
  const k = z / v.zoom;
  return clampView({ zoom: z, x: p.x - k * (p.x - v.x), y: p.y - k * (p.y - v.y) }, size, b);
}

export const wheelZoom = (zoom: number, deltaY: number) => zoom * Math.exp(-deltaY * 0.0022);

/** Centre the view on a world point without changing the zoom. */
export const centerOn = (v: View, world: { x: number; y: number }, size: Size, b: Bounds): View =>
  clampView({ zoom: v.zoom, x: size.w / 2 - v.zoom * world.x, y: size.h / 2 - v.zoom * world.y }, size, b);

export const toWorld = (v: View, p: { x: number; y: number }) => ({ x: (p.x - v.x) / v.zoom, y: (p.y - v.y) / v.zoom });
export const toScreen = (v: View, p: { x: number; y: number }) => ({ x: v.zoom * p.x + v.x, y: v.zoom * p.y + v.y });

/**
 * Keeps the view stable when the layout changes: pick an anchor (the selected node when on screen,
 * otherwise the node nearest the centre), then `t' = t + z·(P_old(a) − P_new(a))`.
 */
export function keepAnchor(
  v: View, size: Size, previous: Layout, next: Layout, selected: string | null,
  ancestorOf: (id: string) => string | null,
): { view: View; anchor: string | null } {
  const onScreen = (id: string) => {
    const p = previous.placed.get(id);
    if (!p) return false;
    const s = toScreen(v, p);
    return s.x >= 0 && s.x <= size.w && s.y >= 0 && s.y <= size.h;
  };
  const survivor = (id: string): string | null => {
    let cur: string | null = id;
    while (cur !== null && !next.placed.has(cur)) cur = ancestorOf(cur);
    return cur;
  };
  let anchor: string | null = selected && onScreen(selected) ? selected : null;
  if (!anchor) {
    let best = Infinity;
    for (const [id, p] of previous.placed) {
      if (!next.placed.has(id)) continue;
      const s = toScreen(v, p);
      const d = (s.x - size.w / 2) ** 2 + (s.y - size.h / 2) ** 2;
      if (d < best || (d === best && anchor !== null && id < anchor)) { best = d; anchor = id; }
    }
  }
  const used = anchor ? survivor(anchor) : null;
  if (!used) return { view: v, anchor: null };
  const a = previous.placed.get(used) ?? previous.placed.get(anchor!);
  const b = next.placed.get(used);
  if (!a || !b) return { view: v, anchor: null };
  return { view: { zoom: v.zoom, x: v.x + v.zoom * (a.x - b.x), y: v.y + v.zoom * (a.y - b.y) }, anchor: used };
}

// ---- levels of detail ---------------------------------------------------------------------

export type Lod = "full" | "compact" | "blocks";
const HYST = 0.03;

/** Thresholds 0.6 and 0.35 with ±0.03 hysteresis so the detail does not flicker around them. */
export function nextLod(prev: Lod, z: number): Lod {
  const fullUp = z >= 0.6 + HYST, fullDown = z < 0.6 - HYST;
  const compactUp = z >= 0.35 + HYST, compactDown = z < 0.35 - HYST;
  if (prev === "full") return fullDown ? (compactDown ? "blocks" : "compact") : "full";
  if (prev === "compact") return fullUp ? "full" : compactDown ? "blocks" : "compact";
  return compactUp ? (fullUp ? "full" : "compact") : "blocks";
}

/** World size of text that must be at least 9 screen pixels. */
export const minTextWorldSize = (zoom: number, base = 12) => Math.max(base, 9 / zoom);

// ---- culling ------------------------------------------------------------------------------

/** World rectangle visible in the canvas, plus one row and one column of margin. */
export function visibleWorld(v: View, size: Size, colMargin: number, rowMargin: number) {
  return {
    minX: -v.x / v.zoom - colMargin, minY: -v.y / v.zoom - rowMargin,
    maxX: (size.w - v.x) / v.zoom + colMargin, maxY: (size.h - v.y) / v.zoom + rowMargin,
  };
}
export const intersects = (a: Bounds, b: Bounds) => a.minX <= b.maxX && a.maxX >= b.minX && a.minY <= b.maxY && a.maxY >= b.minY;
export const nodeBox = (p: { x: number; y: number }): Bounds => ({ minX: p.x - W / 2, maxX: p.x + W / 2, minY: p.y - H / 2, maxY: p.y + H / 2 });

// ---- minimap ------------------------------------------------------------------------------

export interface MinimapFrame { s: number; ox: number; oy: number }

/** `s = max(min(Mw/Bx, Mh/By), min(Mw/Bx, 0.04))`: the floor keeps tall trees from becoming a thin line. */
export function minimapFrame(b: Bounds, v: View, size: Size, mw: number, mh: number, frozen?: MinimapFrame): MinimapFrame {
  if (frozen) return frozen;
  const bx = b.maxX - b.minX, by = b.maxY - b.minY;
  const s = Math.max(Math.min(mw / bx, mh / by), Math.min(mw / bx, 0.04));
  const c = { x: (size.w / 2 - v.x) / v.zoom, y: (size.h / 2 - v.y) / v.zoom };
  const offset = (extent: number, mapSize: number, min: number, center: number) =>
    s * extent <= mapSize ? (mapSize - s * extent) / 2 : -clamp(s * (center - min) - mapSize / 2, 0, s * extent - mapSize);
  return { s, ox: offset(bx, mw, b.minX, c.x), oy: offset(by, mh, b.minY, c.y) };
}

export const toMinimap = (f: MinimapFrame, b: Bounds, p: { x: number; y: number }) => ({ x: f.s * (p.x - b.minX) + f.ox, y: f.s * (p.y - b.minY) + f.oy });

export function minimapViewport(f: MinimapFrame, b: Bounds, v: View, size: Size) {
  return { x: f.s * (-v.x / v.zoom - b.minX) + f.ox, y: f.s * (-v.y / v.zoom - b.minY) + f.oy, w: (f.s * size.w) / v.zoom, h: (f.s * size.h) / v.zoom };
}

/** A click on the map centres the view on that point: `t = V/2 − z·(Bmin + (m − o)/s)`. */
export function viewFromMinimapPoint(f: MinimapFrame, b: Bounds, v: View, size: Size, m: { x: number; y: number }): View {
  return clampView({
    zoom: v.zoom,
    x: size.w / 2 - v.zoom * (b.minX + (m.x - f.ox) / f.s),
    y: size.h / 2 - v.zoom * (b.minY + (m.y - f.oy) / f.s),
  }, size, b);
}

/** Dragging by Δm moves the view by `−z·Δm/s`, with the frame frozen for the whole drag. */
export function viewFromMinimapDrag(f: MinimapFrame, b: Bounds, v: View, size: Size, dm: { x: number; y: number }): View {
  return clampView({ zoom: v.zoom, x: v.x - (v.zoom * dm.x) / f.s, y: v.y - (v.zoom * dm.y) / f.s }, size, b);
}

export { W as NODE_W, H as NODE_H };
