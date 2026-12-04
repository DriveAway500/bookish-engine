import { Minus, Plus } from "lucide-react";
import { Button } from "@/shared/ui/button";

/** Zoom controls, bottom right. Only shown while zooming (the parent toggles `visible`). */
export function CanvasToolbar({
  zoom,
  canZoomIn,
  canZoomOut,
  visible,
  onZoom,
  onHold,
  onRelease,
}: {
  zoom: number;
  canZoomIn: boolean;
  canZoomOut: boolean;
  visible: boolean;
  onZoom: (factor: number) => void;
  /** Pointer/focus is on the controls: keep them visible. */
  onHold: () => void;
  /** Pointer/focus left the controls: let them fade out. */
  onRelease: () => void;
}) {
  if (!visible) return null;
  return (
    <div
      data-canvas-ui
      onPointerDown={(event) => event.stopPropagation()}
      onDoubleClick={(event) => event.stopPropagation()}
      onPointerEnter={onHold}
      onPointerLeave={onRelease}
      onFocus={onHold}
      onBlur={onRelease}
      className="pointer-events-none absolute inset-x-0 bottom-0 flex h-14 items-center justify-end px-6"
    >
      <div className="pointer-events-auto flex items-center gap-1 rounded-card border border-border bg-card p-1 shadow-sm">
        <Button variant="ghost" size="icon" onClick={() => onZoom(1 / 1.2)} disabled={!canZoomOut} aria-label="Zoom out" title="Zoom out"><Minus size={14} /></Button>
        <span className="w-12 text-center text-xs tabular-nums text-muted" aria-live="polite">{Math.round(zoom * 100)}%</span>
        <Button variant="ghost" size="icon" onClick={() => onZoom(1.2)} disabled={!canZoomIn} aria-label="Zoom in" title="Zoom in"><Plus size={14} /></Button>
      </div>
    </div>
  );
}
