import type { PieceLayout } from "@/state";

export const HEADER_H = 38;
export const MIN_Z = 0.25;
export const MAX_Z = 2;
export interface Rect { x: number; y: number; w: number; h: number }
export interface Pt { x: number; y: number }
export type Side = "top" | "right" | "bottom" | "left";

/** Midpoint of one side of a rect (where its connection dot sits). */
export const sidePoint = (r: Rect, side: Side): Pt =>
  side === "top" ? { x: r.x + r.w / 2, y: r.y }
  : side === "bottom" ? { x: r.x + r.w / 2, y: r.y + r.h }
  : side === "left" ? { x: r.x, y: r.y + r.h / 2 }
  : { x: r.x + r.w, y: r.y + r.h / 2 };

export const effectiveRect = (l: PieceLayout, dx = 0, dy = 0): Rect => ({ x: l.x + dx, y: l.y + dy, w: l.w, h: l.collapsed ? HEADER_H : l.h });

export interface Link { d: string; mid: Pt; end: Pt; angle: number }

/** Anchors on the most separated axis of two rects; returns an SVG path and label midpoint. */
export function link(a: Rect, b: Rect, straight: boolean): Link {
  const ac = { x: a.x + a.w / 2, y: a.y + a.h / 2 };
  const bc = { x: b.x + b.w / 2, y: b.y + b.h / 2 };
  const dx = Math.abs(bc.x - ac.x);
  const dy = Math.abs(bc.y - ac.y);
  const gapX = Math.max(0, b.x - (a.x + a.w), a.x - (b.x + b.w));
  const gapY = Math.max(0, b.y - (a.y + a.h), a.y - (b.y + b.h));
  const horizontal = gapX === gapY ? dx >= dy : gapX > gapY;
  let p0: Pt, p3: Pt, c1: Pt, c2: Pt;
  if (horizontal) {
    const right = bc.x >= ac.x;
    p0 = { x: right ? a.x + a.w : a.x, y: ac.y };
    p3 = { x: right ? b.x : b.x + b.w, y: bc.y };
    const k = Math.max(40, Math.abs(p3.x - p0.x) / 2);
    c1 = { x: p0.x + (right ? k : -k), y: p0.y }; c2 = { x: p3.x + (right ? -k : k), y: p3.y };
  } else {
    const down = bc.y >= ac.y;
    p0 = { x: ac.x, y: down ? a.y + a.h : a.y };
    p3 = { x: bc.x, y: down ? b.y : b.y + b.h };
    const k = Math.max(40, Math.abs(p3.y - p0.y) / 2);
    c1 = { x: p0.x, y: p0.y + (down ? k : -k) }; c2 = { x: p3.x, y: p3.y + (down ? -k : k) };
  }
  if (straight) {
    return { d: `M${p0.x},${p0.y} L${p3.x},${p3.y}`, mid: { x: (p0.x + p3.x) / 2, y: (p0.y + p3.y) / 2 }, end: p3, angle: Math.atan2(p3.y - p0.y, p3.x - p0.x) };
  }
  const mid = { x: (p0.x + 3 * c1.x + 3 * c2.x + p3.x) / 8, y: (p0.y + 3 * c1.y + 3 * c2.y + p3.y) / 8 };
  return { d: `M${p0.x},${p0.y} C${c1.x},${c1.y} ${c2.x},${c2.y} ${p3.x},${p3.y}`, mid, end: p3, angle: Math.atan2(p3.y - c2.y, p3.x - c2.x) };
}

export const PIECE_COLORS: { key: string; label: string; value: string | null }[] = [
  { key: "none", label: "Default", value: null },
  { key: "sage", label: "Sage", value: "#6f9a7a" },
  { key: "sand", label: "Sand", value: "#c9a45c" },
  { key: "sky", label: "Sky", value: "#6f93c4" },
  { key: "rose", label: "Rose", value: "#c47a6a" },
];

export const cardBg = (color?: string) => (color ? `color-mix(in srgb, ${color} 15%, var(--card))` : "var(--card)");
