import { Maximize, Minus, Plus } from "lucide-react";
import { Button } from "@/shared/ui/button";

/** Bottom strip of the canvas region: zoom controls on the right. */
export function CanvasToolbar({
  zoom,
  canZoomIn,
  canZoomOut,
  onZoom,
  onFit,
  onResetZoom,
}: {
  zoom: number;
  canZoomIn: boolean;
  canZoomOut: boolean;
  onZoom: (factor: number) => void;
  onFit: () => void;
  onResetZoom: () => void;
}) {
  return (
    <div
      data-canvas-ui
      onPointerDown={(event) => event.stopPropagation()}
      onDoubleClick={(event) => event.stopPropagation()}
      className="pointer-events-none absolute inset-x-0 bottom-0 flex h-14 items-center justify-end px-6"
    >
      <div className="pointer-events-auto flex items-center gap-1 rounded-card border border-border bg-card p-1 shadow-sm">
        <Button variant="ghost" size="icon" onClick={() => onZoom(1 / 1.2)} disabled={!canZoomOut} aria-label="Zoom out" title="Zoom out"><Minus size={14} /></Button>
        <button
          type="button"
          onClick={onResetZoom}
          className="w-12 rounded text-center text-xs tabular-nums text-muted hover:bg-hover hover:text-fg focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent"
          aria-label="Reset zoom to 100%"
          title="Reset zoom to 100%"
          aria-live="polite"
        >
          {Math.round(zoom * 100)}%
        </button>
        <Button variant="ghost" size="icon" onClick={() => onZoom(1.2)} disabled={!canZoomIn} aria-label="Zoom in" title="Zoom in"><Plus size={14} /></Button>
        <span className="mx-0.5 h-4 w-px bg-border" />
        <Button variant="ghost" size="icon" onClick={onFit} aria-label="Fit to screen" title="Fit to screen"><Maximize size={14} /></Button>
      </div>
    </div>
  );
}