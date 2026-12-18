import { useEffect } from "react";
import { ChevronsDownUp, ChevronsUpDown, Crosshair, ListTree, List, LocateFixed, SkipBack, SkipForward, Search, X } from "lucide-react";
import { useGitTreeStore } from "@/state";
import { Button } from "@/shared/ui/button";
import { Switch } from "@/shared/ui/switch";
import { cn } from "@/lib/utils";
import { ancestorsOf, stepChange } from "./model";
import { pluralize } from "./statuses";
import { useTreeView } from "./useTreeView";

export function FilterSection() {
  const { vis, search } = useTreeView();
  const s = useGitTreeStore();
  return (
    <div className="space-y-3">
      <div>
        <label htmlFor="gt-search" className="mb-1 block text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Search tree</label>
        <div className="relative">
          <Search size={13} className="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-muted" />
          <input
            id="gt-search"
            ref={search}
            value={s.query}
            onChange={(e) => s.setQuery(e.target.value)}
            onKeyDown={(e) => { if (e.key === "Escape" && s.query) { e.preventDefault(); e.stopPropagation(); s.setQuery(""); } }}
            placeholder="File name or path in this repository"
            className="h-8 w-full rounded-input border border-border bg-field pl-8 pr-7 text-[13px] outline-none placeholder:text-faint focus:border-accent"
          />
          {s.query && (
            <button type="button" aria-label="Clear tree search" onClick={() => s.setQuery("")} className="absolute right-1.5 top-1/2 -translate-y-1/2 rounded p-1 text-muted hover:bg-hover hover:text-fg"><X size={12} /></button>
          )}
        </div>
        {vis?.searching && <p className="mt-1 text-[11px] text-muted" aria-live="polite">Showing {pluralize(vis.matches.size, "match", "matches")} only, with their folders. Other items are hidden by the search.</p>}
      </div>
      <div className="space-y-2">
        <div><Switch checked={s.onlyChanged} onCheckedChange={s.setOnlyChanged} label="Only changed" /></div>
        {s.onlyChanged && vis && (
          <p className="pl-1 text-[11px] text-muted" aria-live="polite">
            {vis.hiddenUnchanged > 0 ? `${vis.hiddenUnchanged} unchanged ${vis.hiddenUnchanged === 1 ? "item" : "items"} hidden (filtered, nothing is missing)` : "No unchanged items to hide"}
          </p>
        )}
        <div><Switch checked={s.showIgnored} onCheckedChange={s.setShowIgnored} label="Show ignored" /></div>
        <div><Switch checked={s.renameRelations} onCheckedChange={s.setRenameRelations} label="Rename relations" /></div>
      </div>
    </div>
  );
}

export function NavigationSection() {
  const { model, changeOrder, canvas } = useTreeView();
  const s = useGitTreeStore();
  const dirs = model ? [...model.nodes.values()].filter((n) => n.kind === "dir" && n.path !== "").map((n) => n.path) : [];
  const selectedNode = s.selected !== null ? model?.nodes.get(s.selected) : undefined;

  const reveal = (path: string) => {
    if (!model) return;
    s.openPath(ancestorsOf(model, path));
    s.select(path);
    requestAnimationFrame(() => canvas.current?.center(path));
  };
  const step = (dir: 1 | -1) => {
    if (!model) return;
    const next = stepChange(model, changeOrder, s.selected, dir);
    if (next) reveal(next);
  };

  // Keep the keyboard shortcut hint truthful: N/P work on the canvas only.
  useEffect(() => undefined, []);
  const btn = "gap-1.5 px-2";
  return (
    <div className="space-y-2">
      <div className="flex flex-wrap gap-1.5">
        <Button size="sm" variant="ghost" className={btn} onClick={() => s.setExpanded(dirs, true)} disabled={!model}><ChevronsUpDown size={13} /> Expand all</Button>
        <Button size="sm" variant="ghost" className={btn} onClick={() => s.setExpanded(dirs, false)} disabled={!model}><ChevronsDownUp size={13} /> Collapse all</Button>
        <Button size="sm" variant="ghost" className={btn} disabled={!selectedNode} onClick={() => selectedNode && s.openPath(ancestorsOf(model!, selectedNode.path))}><Crosshair size={13} /> Expand to selection</Button>
        <Button size="sm" variant="ghost" className={btn} disabled={!selectedNode || s.viewMode === "list"} onClick={() => s.selected !== null && reveal(s.selected)}><LocateFixed size={13} /> Center selection</Button>
      </div>
      <div className="flex items-center justify-between gap-2">
        <div role="radiogroup" aria-label="View" className="flex rounded-input border border-border p-0.5 text-[11px]">
          {([["tree", "Tree", ListTree], ["list", "List", List]] as const).map(([mode, label, Icon]) => (
            <button key={mode} type="button" role="radio" aria-checked={s.viewMode === mode} onClick={() => s.setViewMode(mode)} className={cn("flex h-6 items-center gap-1 rounded-[5px] px-2", s.viewMode === mode ? "bg-soft font-semibold text-fg" : "text-muted hover:text-fg")}>
              <Icon size={12} /> {label}
            </button>
          ))}
        </div>
        <div className="flex items-center gap-0.5">
          <Button variant="ghost" size="icon" title="Previous change (P)" aria-label="Previous change" disabled={changeOrder.length === 0} onClick={() => step(-1)}><SkipBack size={13} /></Button>
          <Button variant="ghost" size="icon" title="Next change (N)" aria-label="Next change" disabled={changeOrder.length === 0} onClick={() => step(1)}><SkipForward size={13} /></Button>
        </div>
      </div>
    </div>
  );
}
