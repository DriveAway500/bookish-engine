import { useRef, useState } from "react";
import { Minus, Plus } from "lucide-react";
import { Button } from "@/shared/ui/button";
import { BUTTON_STEP, minimapFrame, minimapViewport, toMinimap, viewFromMinimapDrag, viewFromMinimapPoint, type MinimapFrame, type Size, type View } from "./camera";
import type { Bounds, Layout } from "./layout";
import { H, W } from "./layout";
import type { Model } from "./model";
import { STATUS } from "./statuses";

const MW = 168;
const MH = 108;
const MAX_BLOCKS = 4000;

/** Map on top, `−  percentage  +` below. No fit buttons. All colours are theme tokens. */
export function TreeMinimap({ layout, model, view, size, bounds, onView, onZoom }: {
  layout: Layout; model: Model; view: View; size: Size; bounds: Bounds;
  onView: (v: View) => void; onZoom: (factor: number) => void;
}) {
  const frozen = useRef<MinimapFrame | null>(null);
  const last = useRef<{ x: number; y: number } | null>(null);
  const [dragging, setDragging] = useState(false);
  const frame = minimapFrame(bounds, view, size, MW, MH, frozen.current ?? undefined);
  const vp = minimapViewport(frame, bounds, view, size);

  const local = (e: React.PointerEvent<SVGSVGElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    return { x: ((e.clientX - r.left) / r.width) * MW, y: ((e.clientY - r.top) / r.height) * MH };
  };
  const down = (e: React.PointerEvent<SVGSVGElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    const m = local(e);
    frozen.current = frame;
    const inside = m.x >= vp.x && m.x <= vp.x + vp.w && m.y >= vp.y && m.y <= vp.y + vp.h;
    if (!inside) onView(viewFromMinimapPoint(frame, bounds, view, size, m));
    last.current = m;
    setDragging(true);
  };
  const move = (e: React.PointerEvent<SVGSVGElement>) => {
    if (!dragging || !frozen.current || !last.current) return;
    const m = local(e);
    onView(viewFromMinimapDrag(frozen.current, bounds, view, size, { x: m.x - last.current.x, y: m.y - last.current.y }));
    last.current = m;
  };
  const up = () => { frozen.current = null; last.current = null; setDragging(false); };

  const ids = layout.order;
  const stride = ids.length > MAX_BLOCKS ? Math.ceil(ids.length / MAX_BLOCKS) : 1;
  const blocks: React.ReactNode[] = [];
  for (let i = 0; i < ids.length; i += stride) {
    const p = layout.placed.get(ids[i]!)!;
    const node = model.nodes.get(ids[i]!);
    const a = toMinimap(frame, bounds, { x: p.x - W / 2, y: p.y - H / 2 });
    const status = node?.change?.status;
    blocks.push(
      <rect
        key={ids[i]}
        x={a.x} y={a.y} width={Math.max(1, W * frame.s)} height={Math.max(1, H * frame.s)} rx={1}
        className={status ? `tone-${STATUS[status].tone}` : undefined}
        style={{ fill: status ? "var(--tone)" : "var(--minimap-block)", opacity: status ? 0.9 : 0.7 }}
      />,
    );
  }

  return (
    <div data-canvas-ui className="absolute bottom-4 right-4 z-10 overflow-hidden rounded-card border border-border bg-card/95">
      <svg
        width={MW} height={MH} viewBox={`0 0 ${MW} ${MH}`} role="img" aria-label="Tree minimap: drag to move the view"
        className="block cursor-grab touch-none active:cursor-grabbing"
        onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up}
      >
        <g>{blocks}</g>
        <rect x={vp.x} y={vp.y} width={vp.w} height={vp.h} fill="none" strokeWidth={1.5} style={{ stroke: "var(--minimap-viewport)", fill: "color-mix(in srgb, var(--minimap-viewport) 14%, transparent)" }} />
      </svg>
      <div className="flex items-center justify-between border-t border-border px-1 py-0.5">
        <Button variant="ghost" size="icon" aria-label="Zoom out" title="Zoom out (−)" onClick={() => onZoom(1 / BUTTON_STEP)}><Minus size={13} /></Button>
        <span className="min-w-[3ch] text-center text-[11px] tabular-nums text-muted" aria-live="polite">{Math.round(view.zoom * 100)}%</span>
        <Button variant="ghost" size="icon" aria-label="Zoom in" title="Zoom in (+)" onClick={() => onZoom(BUTTON_STEP)}><Plus size={13} /></Button>
      </div>
    </div>
  );
}
