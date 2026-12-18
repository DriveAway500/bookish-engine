import { AlertTriangle, ArrowDownUp, RotateCw } from "lucide-react";
import { useGitTreeStore, useVersionsStore } from "@/state";
import { Button } from "@/shared/ui/button";
import { cn } from "@/lib/utils";
import { CountChips } from "./parts";
import { ordinal, parentIndex, presetsFor } from "./refs";
import { RefSelect } from "./RefSelect";
import { emptyCounts, pluralize, STATUS } from "./statuses";
import { CHIP_ORDER } from "./statuses";

export function ComparisonSection() {
  const s = useGitTreeStore();
  const log = useVersionsStore((v) => v.log);
  const headHasParent = (log[0]?.parents.length ?? 0) > 0;
  const presets = presetsFor(s.refs, headHasParent);
  const data = s.data;
  const summary = data?.summary;
  const counts = emptyCounts();
  if (summary) {
    counts.added = summary.added; counts.modified = summary.modified; counts.deleted = summary.deleted; counts.renamed = summary.renamed;
    counts.type_changed = summary.type_changed; counts.untracked = summary.untracked; counts.conflicted = summary.conflicted;
  }
  const baseOk = s.checks.base.resolved?.kind === "commit";
  const pIndex = parentIndex(s.checks.base.resolved, s.checks.target.resolved);
  const merge = s.checks.target.resolved;
  const fresh = data !== null && s.dataKey === `${s.base}|${s.target}|${s.mergeBase ? "mb" : "direct"}|${s.showIgnored ? "ign" : "-"}`;

  return (
    <div className="space-y-3">
      <div className="space-y-2.5">
        <RefSelect side="base" value={s.base} check={s.checks.base} onCommit={(base) => s.setComparison({ base })} />
        <div className="flex items-center gap-2">
          <span className="h-px flex-1 bg-border" />
          <Button variant="ghost" size="icon" title="Swap Base and Target" aria-label="Swap Base and Target" onClick={s.swap}><ArrowDownUp size={14} /></Button>
          <span className="h-px flex-1 bg-border" />
        </div>
        <RefSelect side="target" value={s.target} check={s.checks.target} onCommit={(target) => s.setComparison({ target })} />
      </div>

      {pIndex !== null && merge && (
        <div className="rounded-card border border-border bg-soft px-3 py-2 text-xs">
          <label className="flex items-center justify-between gap-2">
            <span className="font-medium">Parent</span>
            <select
              value={pIndex}
              onChange={(e) => s.setComparison({ base: merge.parents[Number(e.target.value)]! })}
              className="h-7 rounded-input border border-border bg-field px-2 text-xs"
              aria-label="Parent of the merge commit to compare against"
            >
              {merge.parents.map((_, i) => <option key={i} value={i}>{ordinal(i)} parent</option>)}
            </select>
          </label>
          <p className="mt-1 text-muted">Comparing against {pIndex === 0 ? "first" : ordinal(pIndex)} parent · this is a merge commit</p>
        </div>
      )}

      <div role="radiogroup" aria-label="How the two sides are compared" className="flex rounded-input border border-border p-0.5 text-[11px]">
        {([false, true] as const).map((mb) => (
          <button
            key={String(mb)}
            type="button"
            role="radio"
            aria-checked={s.mergeBase === mb}
            disabled={mb && !baseOk}
            title={mb ? "A...B: from the merge base of both sides to B" : "A..B: the direct difference between the two snapshots"}
            onClick={() => s.mergeBase !== mb && s.setComparison({ mergeBase: mb })}
            className={cn("h-6 flex-1 rounded-[5px] px-1.5 disabled:cursor-not-allowed disabled:opacity-40", s.mergeBase === mb ? "bg-soft font-semibold text-fg" : "text-muted hover:text-fg")}
          >
            {mb ? "Merge base (A...B)" : "Direct (A..B)"}
          </button>
        ))}
      </div>
      {s.mergeBase && data?.used_merge_base && data.effective_base.short_id && (
        <p className="text-[11px] text-muted">Merge base: <span className="font-mono">{data.effective_base.short_id}</span> {data.effective_base.summary}</p>
      )}

      {presets.length > 0 && (
        <div className="flex flex-wrap gap-1.5" role="group" aria-label="Comparison presets">
          {presets.map((p) => {
            const on = s.base === p.base && s.target === p.target && s.mergeBase === p.mergeBase;
            return (
              <button
                key={p.id}
                type="button"
                title={p.title}
                aria-pressed={on}
                onClick={() => s.setComparison({ base: p.base, target: p.target, mergeBase: p.mergeBase })}
                className={cn("max-w-full truncate rounded-full border px-2 py-0.5 text-[11px]", on ? "border-accent bg-soft font-semibold" : "border-border text-muted hover:border-faint hover:text-fg")}
              >
                {p.label}
              </button>
            );
          })}
        </div>
      )}

      {s.error && !(s.invalid && s.checks[s.invalid].state === "error") && (
        <div role="alert" className="tone-danger tone-chip rounded-card px-3 py-2 text-xs">
          <p className="flex items-start gap-1.5"><AlertTriangle size={13} className="mt-0.5 shrink-0" /><span className="break-words">{s.error}</span></p>
          <Button size="sm" className="mt-2" onClick={() => void s.refresh()}><RotateCw size={12} /> Retry</Button>
        </div>
      )}

      <div aria-live="polite">
        {summary && (
          <div className={cn("space-y-1.5", !fresh && "opacity-60")}>
            <p className="text-[13px] font-medium">
              {pluralize(summary.files, "file")} changed · <span className="text-add-fg">+{summary.additions}</span> <span className="text-del-fg">−{summary.deletions}</span>
            </p>
            <CountChips counts={counts} className="flex-wrap" />
            {summary.no_net_change > 0 && <p className="text-[11px] text-muted">{pluralize(summary.no_net_change, "file")} staged then reverted: no net change (not counted above)</p>}
            {summary.ignored > 0 && <p className="text-[11px] text-muted">{summary.ignored} ignored</p>}
            <details className="text-[11px] text-muted">
              <summary className="cursor-pointer select-none hover:text-fg">Status legend</summary>
              <ul className="mt-1 space-y-0.5">
                {CHIP_ORDER.map((st) => <li key={st}><span className="font-mono font-semibold">{STATUS[st].abbr}</span> {STATUS[st].label} · {STATUS[st].description}</li>)}
                <li><span className="font-mono font-semibold">S ● U ○</span> staged / unstaged changes (● has changes, ○ none)</li>
              </ul>
            </details>
          </div>
        )}
        {!summary && s.loading && <p className="text-xs text-muted">Comparing…</p>}
      </div>
    </div>
  );
}
