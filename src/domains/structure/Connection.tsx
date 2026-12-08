import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import type { Connection as Conn } from "@/state";
import { useStructureStore, useUiConfigStore } from "@/state";
import { ContextContent, ContextItem, ContextMenu, ContextSeparator, ContextTrigger } from "@/shared/ui/menu";
import { cn } from "@/lib/utils";
import { link, type Rect } from "./geometry";

interface Props {
  conn: Conn;
  a: Rect;
  b: Rect;
  styleKey: string;
  selected: boolean;
  overridden?: boolean;
  overrideReason?: string | null;
  editing: boolean;
  onSelect: (id: number | null) => void;
  onEdit: (id: number | null) => void;
}

/** SVG arrow only; the label chip is rendered separately in the HTML layer (`ConnectionLabel`). */
export function ConnectionArrow({
  conn,
  a,
  b,
  styleKey,
  selected,
  overridden = false,
  overrideReason,
  muted = false,
  onSelect,
  onEdit,
  zoom,
}: Pick<Props, "conn" | "a" | "b" | "styleKey" | "selected" | "overridden" | "overrideReason" | "onSelect" | "onEdit"> & { zoom: number; /** An endpoint is ignored: the arrow no longer affects the document. */ muted?: boolean }) {
  const st = useUiConfigStore((s) => s.connStyles[styleKey]);
  const [hovered, setHovered] = useState(false);
  const [focused, setFocused] = useState(false);
  const l = link(a, b, st?.straight ?? false);
  const active = selected || hovered || focused;
  const stroke = overridden ? "#dc4545" : active ? "var(--accent)" : "var(--faint)";
  const overrideDescription = overrideReason === "cycle_resolution"
    ? "Removed to break a cycle: this arrow does not affect the order"
    : "Ordering overridden";
  const ah = 7 / zoom;
  const ax = l.end.x, ay = l.end.y, ang = l.angle;
  const head = `M${ax},${ay} L${ax - ah * Math.cos(ang - 0.45)},${ay - ah * Math.sin(ang - 0.45)} M${ax},${ay} L${ax - ah * Math.cos(ang + 0.45)},${ay - ah * Math.sin(ang + 0.45)}`;

  const handleKeyDown = (event: KeyboardEvent<SVGGElement>) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    event.stopPropagation();
    onSelect(conn.id);
  };

  return (
    <ContextMenu>
      <ContextTrigger asChild>
        <g
          data-connection
          role="button"
          tabIndex={0}
          aria-label={`Connection from ${conn.from} to ${conn.to}${conn.label ? `: ${conn.label}` : ""}${overridden ? `. ${overrideDescription}` : ""}`}
          aria-pressed={selected}
          onFocus={() => setFocused(true)}
          onBlur={() => setFocused(false)}
          onKeyDown={handleKeyDown}
          onPointerDown={(event) => event.stopPropagation()}
          onDoubleClick={(event) => { event.stopPropagation(); onSelect(conn.id); onEdit(conn.id); }}
          onPointerEnter={() => setHovered(true)}
          onPointerLeave={() => setHovered(false)}
          opacity={muted && !active ? 0.35 : 1}
          className="outline-none focus-visible:opacity-100"
        >
          {muted && <title>One end is ignored: this arrow does not affect the generated document</title>}
          {overridden && <title>{overrideDescription}</title>}
          <path d={l.d} fill="none" stroke="transparent" strokeWidth={14} className="pointer-events-auto cursor-pointer" onClick={(event) => { event.stopPropagation(); onSelect(conn.id); }} />
          <path d={l.d} fill="none" stroke={stroke} strokeWidth={overridden ? (active ? 2.8 : 2.4) : active ? 2 : 1.5} strokeDasharray={st?.dashed || muted ? "6 5" : undefined} opacity={active || overridden ? 1 : 0.75} />
          <path d={head} fill="none" stroke={stroke} strokeWidth={overridden ? (active ? 2.8 : 2.4) : active ? 2 : 1.5} strokeLinecap="round" opacity={active || overridden ? 1 : 0.85} />
        </g>
      </ContextTrigger>
      <ContextContent>
        <ContextItem onSelect={() => { onSelect(conn.id); onEdit(conn.id); }}>Edit label</ContextItem>
        <ContextSeparator />
        <ContextItem onSelect={() => useUiConfigStore.getState().setConnStyle(styleKey, { straight: !(st?.straight ?? false) })}>{st?.straight ? "Curved line" : "Straight line"}</ContextItem>
        <ContextItem onSelect={() => useUiConfigStore.getState().setConnStyle(styleKey, { dashed: !(st?.dashed ?? false) })}>{st?.dashed ? "Solid line" : "Dashed line"}</ContextItem>
        <ContextSeparator />
        <ContextItem danger onSelect={() => { useStructureStore.getState().removeConnection(conn.id); onSelect(null); onEdit(null); }}>Remove connection</ContextItem>
      </ContextContent>
    </ContextMenu>
  );
}

export function ConnectionLabel({ conn, a, b, styleKey, selected, editing, onSelect, onEdit }: Props) {
  const st = useUiConfigStore((s) => s.connStyles[styleKey]);
  const update = useStructureStore((s) => s.updateConnection);
  const remove = useStructureStore((s) => s.removeConnection);
  const l = link(a, b, st?.straight ?? false);
  const [draft, setDraft] = useState(conn.label);
  const input = useRef<HTMLInputElement>(null);
  const cancelOnBlur = useRef(false);

  useEffect(() => {
    if (editing) {
      cancelOnBlur.current = false;
      setDraft(conn.label);
      requestAnimationFrame(() => input.current?.select());
    }
  }, [editing, conn.label]);
  const commit = () => {
    if (cancelOnBlur.current) { cancelOnBlur.current = false; return; }
    update(conn.id, { label: draft.trim() });
    onEdit(null);
  };

  if (!conn.label && !selected && !editing) return null;
  return (
    <ContextMenu>
      <ContextTrigger asChild>
        <div data-label style={{ left: l.mid.x, top: l.mid.y }} className="absolute z-[5] -translate-x-1/2 -translate-y-1/2" onPointerDown={(event) => event.stopPropagation()}>
          {editing ? (
            <input
              ref={input}
              value={draft}
              onChange={(event) => setDraft(event.target.value)}
              onBlur={commit}
              onKeyDown={(event) => {
                if (event.key === "Enter") { event.preventDefault(); commit(); }
                if (event.key === "Escape") { event.preventDefault(); cancelOnBlur.current = true; setDraft(conn.label); onEdit(null); }
                event.stopPropagation();
              }}
              className="w-40 max-w-[180px] rounded-input border border-accent bg-card px-1.5 py-0.5 text-center text-[11px] outline-none"
              aria-label="Connection label"
            />
          ) : (
            <button
              onClick={(event) => { event.stopPropagation(); onSelect(conn.id); }}
              onDoubleClick={(event) => { event.stopPropagation(); onEdit(conn.id); }}
              className={cn("block max-w-[180px] truncate rounded px-1.5 py-0.5 text-[11px] text-muted", selected ? "bg-card ring-1 ring-accent" : "bg-canvas")}
              title={conn.label || "Double-click to edit label"}
            >
              {conn.label || "add label"}
            </button>
          )}
        </div>
      </ContextTrigger>
      <ContextContent>
        <ContextItem onSelect={() => onEdit(conn.id)}>Edit label</ContextItem>
        <ContextSeparator />
        <ContextItem onSelect={() => useUiConfigStore.getState().setConnStyle(styleKey, { straight: !(st?.straight ?? false) })}>{st?.straight ? "Curved line" : "Straight line"}</ContextItem>
        <ContextItem onSelect={() => useUiConfigStore.getState().setConnStyle(styleKey, { dashed: !(st?.dashed ?? false) })}>{st?.dashed ? "Solid line" : "Dashed line"}</ContextItem>
        <ContextSeparator />
        <ContextItem danger onSelect={() => { remove(conn.id); onSelect(null); onEdit(null); }}>Remove connection</ContextItem>
      </ContextContent>
    </ContextMenu>
  );
}
