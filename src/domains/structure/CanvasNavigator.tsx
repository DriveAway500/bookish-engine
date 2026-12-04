import { useRef, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import { Minus, Plus } from "lucide-react";
import { Button } from "@/shared/ui/button";
import type { Rect } from "./geometry";

const W = 168, H = 108;
/** Minimap framing: world-space origin/extent shown and the world→minimap scale. */
interface Frame { ux: number; uy: number; uw: number; uh: number; k: number }
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

/**
 * Single navigation tool, bottom right: a minimap (click or drag to move the view) with zoom controls under it.
 * Shown only when the content does not fit the viewport.
 */
export function CanvasNavigator({
  bounds,
  pieces,
  view,
  size,
  canZoomIn,
  canZoomOut,
  onNavigate,
  onZoom,
}: {
  bounds: Rect | null;
  pieces: Rect[];
  view: { x: number; y: number; zoom: number };
  size: { w: number; h: number };
  canZoomIn: boolean;
  canZoomOut: boolean;
  onNavigate: (worldX: number, worldY: number) => void;
  onZoom: (factor: number) => void;
}) {
  // While dragging, the framing is frozen so the viewport rectangle tracks the pointer exactly
  // (the live framing rescales as the view moves, which would make the rectangle drift).
  const frozen = useRef<Frame | null>(null);
  const grab = useRef({ x: 0, y: 0 });
  const [dragging, setDragging] = useState(false);

  if (!bounds || !size.w) return null;
  const vp = { x: -view.x / view.zoom, y: -view.y / view.zoom, w: size.w / view.zoom, h: size.h / view.zoom };
  const inside = bounds.x >= vp.x && bounds.y >= vp.y && bounds.x + bounds.w <= vp.x + vp.w && bounds.y + bounds.h <= vp.y + vp.h;
  if (inside && !dragging) return null;
  const ux = Math.min(bounds.x, vp.x), uy = Math.min(bounds.y, vp.y);
  const uw = Math.max(bounds.x + bounds.w, vp.x + vp.w) - ux, uh = Math.max(bounds.y + bounds.h, vp.y + vp.h) - uy;
  const live: Frame = { ux, uy, uw, uh, k: Math.min(W / uw, H / uh) };
  const f = dragging && frozen.current ? frozen.current : live;

  const pointerWorld = (event: ReactPointerEvent<SVGSVGElement>, fr: Frame) => {
    const rect = event.currentTarget.getBoundingClientRect();
    const x = (event.clientX - rect.left) * (W / rect.width);
    const y = (event.clientY - rect.top) * (H / rect.height);
    return { x: clamp(fr.ux + x / fr.k, fr.ux, fr.ux + fr.uw), y: clamp(fr.uy + y / fr.k, fr.uy, fr.uy + fr.uh) };
  };
  const endDrag = () => { frozen.current = null; setDragging(false); };

  return (
    <div
      data-canvas-ui
      onPointerDown={(event) => event.stopPropagation()}
      onDoubleClick={(event) => event.stopPropagation()}
      className="absolute bottom-6 right-6 w-[168px] overflow-hidden rounded-card border border-border bg-card/90 shadow-sm"
    >
      <svg
        viewBox={`0 0 ${W} ${H}`}
        role="button"
        tabIndex={0}
        aria-label="Canvas minimap. Click or drag to move the view."
        onPointerDown={(event) => {
          if (event.button !== 0) return;
          event.stopPropagation();
          event.preventDefault();
          event.currentTarget.setPointerCapture(event.pointerId);
          frozen.current = live;
          const p = pointerWorld(event, live);
          const onViewport = p.x >= vp.x && p.x <= vp.x + vp.w && p.y >= vp.y && p.y <= vp.y + vp.h;
          // grabbing the viewport keeps the point you grabbed; clicking elsewhere centers on it
          grab.current = onViewport ? { x: p.x - (vp.x + vp.w / 2), y: p.y - (vp.y + vp.h / 2) } : { x: 0, y: 0 };
          setDragging(true);
          onNavigate(p.x - grab.current.x, p.y - grab.current.y);
        }}
        onPointerMove={(event) => {
          if (!dragging || !frozen.current) return;
          const p = pointerWorld(event, frozen.current);
          onNavigate(p.x - grab.current.x, p.y - grab.current.y);
        }}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
        onKeyDown={(event) => {
          if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            event.stopPropagation();
            onNavigate(bounds.x + bounds.w / 2, bounds.y + bounds.h / 2);
          }
        }}
        className={`block h-auto w-full touch-none outline-none ${dragging ? "cursor-grabbing" : "cursor-crosshair"} focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-accent`}
      >
        <rect x="0" y="0" width={W} height={H} fill="transparent" pointerEvents="all" />
        {pieces.map((rect, index) => <rect key={index} x={(rect.x - f.ux) * f.k} y={(rect.y - f.uy) * f.k} width={Math.max(2, rect.w * f.k)} height={Math.max(2, rect.h * f.k)} fill="var(--faint)" opacity=".6" rx="1" />)}
        <rect x={(vp.x - f.ux) * f.k} y={(vp.y - f.uy) * f.k} width={vp.w * f.k} height={vp.h * f.k} fill="none" stroke="var(--accent)" strokeWidth="1.5" />
      </svg>
      <div className="flex items-center justify-between gap-1 border-t border-border p-1">
        <Button variant="ghost" size="icon" onClick={() => onZoom(1 / 1.2)} disabled={!canZoomOut} aria-label="Zoom out" title="Zoom out"><Minus size={14} /></Button>
        <span className="flex-1 text-center text-xs tabular-nums text-muted" aria-live="polite">{Math.round(view.zoom * 100)}%</span>
        <Button variant="ghost" size="icon" onClick={() => onZoom(1.2)} disabled={!canZoomIn} aria-label="Zoom in" title="Zoom in"><Plus size={14} /></Button>
      </div>
    </div>
  );
}
