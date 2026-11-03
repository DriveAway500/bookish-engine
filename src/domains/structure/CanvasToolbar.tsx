import { Maximize, Minus, PenLine, Plus } from "lucide-react";
import { Button } from "@/shared/ui/button";

/** Bottom strip of the canvas region: hint on the left, zoom controls on the right. */
export function CanvasToolbar({ zoom, onZoom, onFit }: { zoom: number; onZoom: (factor: number) => void; onFit: () => void }) {
  return (
    <div className="pointer-events-none absolute inset-x-0 bottom-0 flex h-14 items-center justify-between px-6">
      <span className="flex items-center gap-2 text-[11px] text-muted"><PenLine size={13} /> Canvas view · Write in the editor</span>
      <div className="pointer-events-auto flex items-center gap-1 rounded-card border border-border bg-card p-1 shadow-sm">
        <Button variant="ghost" size="icon" onClick={() => onZoom(1 / 1.2)} aria-label="Zoom out"><Minus size={14} /></Button>
        <span className="w-12 text-center text-xs tabular-nums" aria-live="polite">{Math.round(zoom * 100)}%</span>
        <Button variant="ghost" size="icon" onClick={() => onZoom(1.2)} aria-label="Zoom in"><Plus size={14} /></Button>
        <span className="mx-0.5 h-4 w-px bg-border" />
        <Button variant="ghost" size="icon" onClick={onFit} aria-label="Fit to screen"><Maximize size={14} /></Button>
      </div>
    </div>
  );
}
