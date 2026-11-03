import { useEffect, useRef, useState } from "react";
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
  editing: boolean;
  onSelect: (id: number) => void;
  onEdit: (id: number | null) => void;
}

/** SVG arrow only; the label chip is rendered separately in the HTML layer (`ConnectionLabel`). */
export function ConnectionArrow({ conn, a, b, styleKey, selected, onSelect }: Pick<Props, "conn" | "a" | "b" | "styleKey" | "selected" | "onSelect">) {
  const st = useUiConfigStore((s) => s.connStyles[styleKey]);
  const l = link(a, b, st?.straight ?? false);
  const stroke = selected ? "var(--accent)" : "var(--faint)";
  const ah = 7;
  const ax = l.end.x, ay = l.end.y, ang = l.angle;
  const head = `M${ax},${ay} L${ax - ah * Math.cos(ang - 0.45)},${ay - ah * Math.sin(ang - 0.45)} M${ax},${ay} L${ax - ah * Math.cos(ang + 0.45)},${ay - ah * Math.sin(ang + 0.45)}`;
  return (
    <g>
      <path d={l.d} fill="none" stroke="transparent" strokeWidth={14} className="pointer-events-auto cursor-pointer" onClick={(e) => { e.stopPropagation(); onSelect(conn.id); }} />
      <path d={l.d} fill="none" stroke={stroke} strokeWidth={selected ? 2 : 1.5} strokeDasharray={st?.dashed ? "6 5" : undefined} opacity={selected ? 1 : 0.75} />
      <path d={head} fill="none" stroke={stroke} strokeWidth={selected ? 2 : 1.5} strokeLinecap="round" opacity={selected ? 1 : 0.85} />
    </g>
  );
}

export function ConnectionLabel({ conn, a, b, styleKey, selected, editing, onSelect, onEdit }: Props) {
  const st = useUiConfigStore((s) => s.connStyles[styleKey]);
  const update = useStructureStore((s) => s.updateConnection);
  const remove = useStructureStore((s) => s.removeConnection);
  const l = link(a, b, st?.straight ?? false);
  const [draft, setDraft] = useState(conn.label);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => { if (editing) { setDraft(conn.label); requestAnimationFrame(() => input.current?.select()); } }, [editing, conn.label]);
  const commit = () => { update(conn.id, { label: draft.trim() }); onEdit(null); };

  if (!conn.label && !selected && !editing) return null;
  return (
    <ContextMenu>
      <ContextTrigger asChild>
        <div data-label style={{ left: l.mid.x, top: l.mid.y }} className="absolute z-[5] -translate-x-1/2 -translate-y-1/2" onPointerDown={(e) => e.stopPropagation()}>
          {editing ? (
            <input
              ref={input}
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              onBlur={commit}
              onKeyDown={(e) => { if (e.key === "Enter") commit(); if (e.key === "Escape") onEdit(null); e.stopPropagation(); }}
              className="w-28 rounded-input border border-accent bg-card px-1.5 py-0.5 text-center text-[11px] outline-none"
              aria-label="Connection label"
            />
          ) : (
            <button
              onClick={(e) => { e.stopPropagation(); onSelect(conn.id); }}
              onDoubleClick={(e) => { e.stopPropagation(); onEdit(conn.id); }}
              className={cn("rounded px-1.5 py-0.5 text-[11px] text-muted", selected ? "bg-card ring-1 ring-accent" : "bg-canvas")}
              title="Double-click to edit"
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
        <ContextItem danger onSelect={() => remove(conn.id)}>Remove connection</ContextItem>
      </ContextContent>
    </ContextMenu>
  );
}
