import type { ChangeStatus, ObjectKind, TreeChange } from "@/backend/types";

/** Theme roles a status can use; each one is a CSS variable (`--success`, ...). */
export type Tone = "success" | "warning" | "danger" | "info" | "muted";

export interface StatusMeta {
  /** One-character marker: shown next to the colour so the status survives without it. */
  abbr: string;
  label: string;
  tone: Tone;
  description: string;
}

export const STATUS: Record<ChangeStatus, StatusMeta> = {
  added: { abbr: "A", label: "Added", tone: "success", description: "New in the target" },
  modified: { abbr: "M", label: "Modified", tone: "warning", description: "Content or mode changed" },
  deleted: { abbr: "D", label: "Deleted", tone: "danger", description: "Removed in the target" },
  renamed: { abbr: "R", label: "Renamed", tone: "info", description: "Moved to another path" },
  type_changed: { abbr: "T", label: "Type changed", tone: "warning", description: "File, symlink or submodule changed into another type" },
  untracked: { abbr: "?", label: "Untracked", tone: "info", description: "In the working tree, not tracked by Git" },
  conflicted: { abbr: "!", label: "Conflicted", tone: "danger", description: "Unresolved merge conflict" },
  ignored: { abbr: "I", label: "Ignored", tone: "muted", description: "Ignored by .gitignore" },
  no_net_change: { abbr: "=", label: "No net change", tone: "muted", description: "Staged and unstaged changes cancel out" },
};

/** Order of chips on directories and in the summary; also the severity order (first = most severe). */
export const CHIP_ORDER: ChangeStatus[] = ["conflicted", "renamed", "type_changed", "deleted", "added", "untracked", "modified"];

export type Counts = Record<ChangeStatus, number>;
export const emptyCounts = (): Counts => ({
  added: 0, modified: 0, deleted: 0, renamed: 0, type_changed: 0, untracked: 0, conflicted: 0, ignored: 0, no_net_change: 0,
});

export const KIND_LABEL: Record<ObjectKind, string> = { file: "File", symlink: "Symlink", submodule: "Submodule" };

/** "Staged: modified · Unstaged: modified" (or "none") for tooltips and the footer. */
export function areaText(change: Pick<TreeChange, "staged" | "unstaged">): string {
  const part = (label: string, s: ChangeStatus | null) => `${label}: ${s ? STATUS[s].label.toLowerCase() : "none"}`;
  return `${part("Staged", change.staged)} · ${part("Unstaged", change.unstaged)}`;
}

/** Whether the staged/unstaged indicators apply to this change. */
export const hasAreas = (c: Pick<TreeChange, "staged" | "unstaged">) => c.staged !== null || c.unstaged !== null;

/** The most severe status among the non-zero counts (for reduced levels of detail). */
export function mostSevere(counts: Counts): ChangeStatus | null {
  return CHIP_ORDER.find((s) => counts[s] > 0) ?? null;
}

/** Shortens a name in the middle so both its start and its extension stay readable. */
export function middleEllipsis(text: string, max: number): string {
  if (text.length <= max || max < 5) return text;
  const keep = max - 1;
  const tail = Math.min(Math.ceil(keep * 0.4), 10);
  return `${text.slice(0, keep - tail)}…${text.slice(text.length - tail)}`;
}

export const pluralize = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
