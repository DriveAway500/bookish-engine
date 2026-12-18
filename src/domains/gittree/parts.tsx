import { useState } from "react";
import { Check, Copy } from "lucide-react";
import { toast } from "sonner";
import type { ChangeStatus, TreeChange } from "@/backend/types";
import { cn } from "@/lib/utils";
import { areaText, CHIP_ORDER, STATUS, type Counts } from "./statuses";

export const copyText = (text: string, label: string) => {
  void navigator.clipboard.writeText(text);
  toast.success(`${label} copied`);
};

/** Letter + colour. The letter and the border style keep every status distinguishable without colour. */
export function StatusGlyph({ status, size = "md", className }: { status: ChangeStatus; size?: "sm" | "md"; className?: string }) {
  const meta = STATUS[status];
  return (
    <span
      title={`${meta.label}: ${meta.description}`}
      aria-label={meta.label}
      className={cn(
        `tone-${meta.tone} tone-chip inline-flex shrink-0 items-center justify-center rounded-input font-mono font-semibold leading-none`,
        size === "sm" ? "h-4 min-w-4 px-0.5 text-[10px]" : "h-[18px] min-w-[18px] px-1 text-[11px]",
        status === "deleted" && "border-dashed",
        status === "untracked" && "border-dotted",
        status === "conflicted" && "border-2",
        status === "ignored" && "opacity-70",
        className,
      )}
    >
      {meta.abbr}
    </span>
  );
}

/** `[5 M] [3 A]`: non-zero counts in the fixed severity order; `max` caps them and adds `+n`. */
export function CountChips({ counts, max, className }: { counts: Counts; max?: number; className?: string }) {
  const present = CHIP_ORDER.filter((s) => counts[s] > 0);
  const shown = max === undefined ? present : present.slice(0, max);
  const rest = present.length - shown.length;
  if (present.length === 0) return null;
  return (
    <span className={cn("flex shrink-0 items-center gap-1", className)}>
      {shown.map((s) => (
        <span key={s} title={`${counts[s]} ${STATUS[s].label.toLowerCase()}`} className={cn(`tone-${STATUS[s].tone} tone-chip inline-flex h-[18px] items-center gap-0.5 rounded-input px-1 font-mono text-[10.5px] leading-none`, s === "deleted" && "border-dashed", s === "untracked" && "border-dotted", s === "conflicted" && "border-2")}>
          <span className="tabular-nums">{counts[s]}</span>
          <span className="font-semibold">{STATUS[s].abbr}</span>
        </span>
      ))}
      {rest > 0 && <span className="text-[10.5px] text-muted" title={`${rest} more status${rest > 1 ? "es" : ""}`}>+{rest}</span>}
    </span>
  );
}

/** Staged / unstaged as two labelled markers; ● = has changes there, ○ = none. */
export function AreaMarks({ change, className }: { change: Pick<TreeChange, "staged" | "unstaged">; className?: string }) {
  if (change.staged === null && change.unstaged === null) return null;
  const mark = (letter: string, word: string, value: ChangeStatus | null) => (
    <span aria-label={`${word}: ${value ? STATUS[value].label : "no changes"}`} className={cn("inline-flex items-center gap-0.5", value ? "text-fg" : "text-faint")}>
      <span className="font-semibold">{letter}</span>
      <span aria-hidden>{value ? "●" : "○"}</span>
    </span>
  );
  return (
    <span title={areaText(change)} className={cn("flex shrink-0 items-center gap-1.5 font-mono text-[10px] leading-none", className)}>
      {mark("S", "Staged", change.staged)}
      {mark("U", "Unstaged", change.unstaged)}
    </span>
  );
}

export function LineStats({ additions, deletions, className }: { additions: number | null; deletions: number | null; className?: string }) {
  if (additions === null && deletions === null) return null;
  return (
    <span className={cn("shrink-0 font-mono text-[10.5px] tabular-nums", className)}>
      <span className="text-add-fg">+{additions ?? 0}</span> <span className="text-del-fg">−{deletions ?? 0}</span>
    </span>
  );
}

export function CopyButton({ text, label, className }: { text: string; label: string; className?: string }) {
  const [done, setDone] = useState(false);
  return (
    <button
      type="button"
      title={`Copy ${label}`}
      aria-label={`Copy ${label}`}
      onClick={() => { copyText(text, label); setDone(true); setTimeout(() => setDone(false), 1200); }}
      className={cn("shrink-0 rounded p-0.5 text-faint hover:bg-hover hover:text-fg focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent", className)}
    >
      {done ? <Check size={12} /> : <Copy size={12} />}
    </button>
  );
}

export function Section({ title, open, onToggle, children, actions, id }: {
  title: string; open: boolean; onToggle: () => void; children: React.ReactNode; actions?: React.ReactNode; id: string;
}) {
  return (
    <section aria-labelledby={`${id}-h`} className="border-b border-border">
      <div className="flex h-9 items-center justify-between pl-2 pr-3">
        <button
          type="button"
          id={`${id}-h`}
          aria-expanded={open}
          aria-controls={`${id}-body`}
          onClick={onToggle}
          className="flex min-w-0 flex-1 items-center gap-1 rounded-input px-1 py-1 text-left text-[11px] font-semibold uppercase tracking-[0.1em] text-muted hover:text-fg focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent"
        >
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden className={cn("shrink-0 transition-transform", open && "rotate-90")}><path d="M3 1.5 7 5 3 8.5" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" /></svg>
          <span className="truncate">{title}</span>
        </button>
        {actions}
      </div>
      {open && <div id={`${id}-body`} className="px-4 pb-3">{children}</div>}
    </section>
  );
}
