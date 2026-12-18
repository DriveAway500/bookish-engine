/** Deterministic horizontal tree layout (world units at 100% zoom). */
export const W = 264;
export const H = 40;
export const GH = 72;
export const GV = 16;
export const DX = W + GH;
export const DY = H + GV;

export interface Placed { id: string; x: number; y: number; depth: number; row: number; parent: string | null }
export interface Bounds { minX: number; minY: number; maxX: number; maxY: number }
export interface Layout {
  placed: Map<string, Placed>;
  /** Depth-first pre-order: the order keyboard navigation follows. */
  order: string[];
  rows: number;
  maxDepth: number;
  bounds: Bounds;
}

/**
 * Columns are depths and rows are visible leaves. A directory sits on the row of its first visible
 * child, so expanding it never moves it. `x0`/`y0` is the centre of the root.
 */
export function layoutTree(root: string, childrenOf: (id: string) => string[], x0 = 0, y0 = 0): Layout {
  const placed = new Map<string, Placed>();
  const order: string[] = [];
  let maxDepth = 0;
  const place = (id: string, depth: number, row: number, parent: string | null): number => {
    placed.set(id, { id, x: x0 + depth * DX, y: y0 + row * DY, depth, row, parent });
    order.push(id);
    if (depth > maxDepth) maxDepth = depth;
    const kids = childrenOf(id);
    if (kids.length === 0) return row + 1;
    let next = row;
    for (const kid of kids) next = place(kid, depth + 1, next, id);
    return next;
  };
  const rows = place(root, 0, 0, null);
  return {
    placed, order, rows, maxDepth,
    bounds: { minX: x0 - W / 2, minY: y0 - H / 2, maxX: x0 + maxDepth * DX + W / 2, maxY: y0 + (rows - 1) * DY + H / 2 },
  };
}

export interface Pt { x: number; y: number }

/** Hierarchy edge: a cubic Bézier that stays inside the gutter between two columns. */
export function hierarchyEdge(parent: Pt, child: Pt): { d: string; end: Pt; angle: number } {
  const p0 = { x: parent.x + W / 2, y: parent.y };
  const p3 = { x: child.x - W / 2, y: child.y };
  const p1 = { x: p0.x + GH / 2, y: p0.y };
  const p2 = { x: p3.x - GH / 2, y: p3.y };
  return { d: `M${p0.x},${p0.y} C${p1.x},${p1.y} ${p2.x},${p2.y} ${p3.x},${p3.y}`, end: p3, angle: 0 };
}

/** Rename relation: leaves and re-enters on the right side when both ends share a column. */
export function renameEdge(from: Pt, to: Pt): { d: string; end: Pt; angle: number; box: Bounds } {
  if (from.x === to.x) {
    const right = from.x + W / 2;
    const p0 = { x: right, y: from.y };
    const p3 = { x: right, y: to.y };
    const cx = right + GH;
    return {
      d: `M${p0.x},${p0.y} C${cx},${p0.y} ${cx},${p3.y} ${p3.x},${p3.y}`,
      end: p3, angle: Math.PI,
      box: { minX: right, maxX: right + 0.75 * GH, minY: Math.min(p0.y, p3.y), maxY: Math.max(p0.y, p3.y) },
    };
  }
  const forward = to.x > from.x;
  const p0 = { x: forward ? from.x + W / 2 : from.x - W / 2, y: from.y };
  const p3 = { x: forward ? to.x - W / 2 : to.x + W / 2, y: to.y };
  const k = Math.max(GH / 2, Math.abs(p3.x - p0.x) / 2);
  const dir = forward ? 1 : -1;
  const p1 = { x: p0.x + dir * k, y: p0.y };
  const p2 = { x: p3.x - dir * k, y: p3.y };
  return {
    d: `M${p0.x},${p0.y} C${p1.x},${p1.y} ${p2.x},${p2.y} ${p3.x},${p3.y}`,
    end: p3, angle: forward ? 0 : Math.PI,
    box: { minX: Math.min(p0.x, p3.x), maxX: Math.max(p0.x, p3.x), minY: Math.min(p0.y, p3.y), maxY: Math.max(p0.y, p3.y) },
  };
}

/** Open arrowhead, the same shape as on the structure canvas (size is in screen pixels). */
export function arrowHead(end: Pt, angle: number, zoom: number): string {
  const ah = 7 / zoom;
  const a = (k: number) => `M${end.x},${end.y} L${end.x - ah * Math.cos(angle + k)},${end.y - ah * Math.sin(angle + k)}`;
  return `${a(-0.45)} ${a(0.45)}`;
}
