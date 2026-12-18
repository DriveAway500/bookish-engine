import { useEffect, useMemo, useRef } from "react";
import { Check } from "lucide-react";
import { useGitTreeStore, isViewed } from "@/state";
import { cn } from "@/lib/utils";
import { AreaMarks, LineStats, StatusGlyph } from "./parts";
import { openNodeDiff } from "./actions";
import { useTreeView } from "./useTreeView";

/** Flat list of the changed files: same selection, filters and markers as the tree. */
export function ChangesList() {
  const { model, vis, changeOrder } = useTreeView();
  const selected = useGitTreeStore((s) => s.selected);
  const viewedMap = useGitTreeStore((s) => s.viewed);
  const query = useGitTreeStore((s) => s.query);
  const ref = useRef<HTMLUListElement>(null);

  const rows = useMemo(() => {
    if (!model || !vis) return [];
    return changeOrder
      .map((p) => model.nodes.get(p)!)
      .filter((n) => n.path !== "" && (n.change !== null || n.replacement?.fileChange));
  }, [model, vis, changeOrder]);

  useEffect(() => {
    if (selected) ref.current?.querySelector(`[data-path="${CSS.escape(selected)}"]`)?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  if (!model) return null;
  if (rows.length === 0) {
    return <div className="grid h-full place-items-center bg-canvas text-sm text-muted">{query ? "No changed file matches the search." : "No changed files."}</div>;
  }

  const move = (delta: number) => {
    const i = rows.findIndex((n) => n.path === selected);
    const next = rows[Math.max(0, Math.min(rows.length - 1, (i < 0 ? (delta > 0 ? -1 : rows.length) : i) + delta))];
    if (next) useGitTreeStore.getState().select(next.path);
  };

  return (
    <ul
      ref={ref}
      role="listbox"
      aria-label="Changed files"
      tabIndex={0}
      className="scroll-y h-full min-h-0 flex-1 divide-y divide-border bg-canvas outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-accent"
      onKeyDown={(e) => {
        if (e.key === "ArrowDown") { e.preventDefault(); move(1); }
        else if (e.key === "ArrowUp") { e.preventDefault(); move(-1); }
        else if (e.key === "Enter" && selected) { const n = model.nodes.get(selected); if (n) openNodeDiff(n); }
        else if (e.key === "Escape") { const s = useGitTreeStore.getState(); if (s.query !== "") s.setQuery(""); else s.select(null); }
      }}
    >
      {rows.map((n) => {
        const c = n.change ?? n.replacement!.fileChange!;
        const dir = n.path.includes("/") ? n.path.slice(0, n.path.lastIndexOf("/") + 1) : "";
        const isSel = selected === n.path;
        return (
          <li
            key={n.path}
            role="option"
            aria-selected={isSel}
            data-path={n.path}
            onClick={() => useGitTreeStore.getState().select(n.path)}
            onDoubleClick={() => openNodeDiff(n)}
            className={cn("flex cursor-pointer items-center gap-3 px-4 py-2 text-[13px]", isSel ? "bg-soft shadow-[inset_3px_0_0_var(--accent)]" : "hover:bg-hover")}
          >
            <StatusGlyph status={c.status} />
            <span className="min-w-0 flex-1">
              <span className="block truncate"><span className="text-muted">{dir}</span><span className={cn("font-medium", c.status === "deleted" && "line-through")}>{n.name}</span></span>
              {c.old_path && <span className="block truncate text-[11px] text-muted">from: {c.old_path}{c.similarity !== null ? ` · ${c.similarity}%` : ""}</span>}
            </span>
            <AreaMarks change={c} />
            <LineStats additions={c.additions} deletions={c.deletions} />
            {isViewed(viewedMap, n.path, c.fingerprint) && <Check size={13} className="shrink-0 text-accent" aria-label="Viewed" />}
          </li>
        );
      })}
    </ul>
  );
}
