import { AlertTriangle, FolderGit2, RotateCw } from "lucide-react";
import { useGitTreeStore, useProjectStore, useVersionsStore } from "@/state";
import { REF_WORKING_TREE } from "@/backend/types";
import { useProjectPicker } from "@/hooks";
import { Button } from "@/shared/ui/button";
import { Eyebrow } from "@/shared/ui/misc";
import { ChangesList } from "./ChangesList";
import { TreeCanvas } from "./TreeCanvas";
import { refLabel } from "./refs";
import { pluralize } from "./statuses";
import { useTreeView } from "./useTreeView";

/** Breadcrumb of the selection and a compact status, above the canvas. */
export function HeaderStrip() {
  const { model, rootName } = useTreeView();
  const selected = useGitTreeStore((s) => s.selected);
  const summary = useGitTreeStore((s) => s.data?.summary);
  const loading = useGitTreeStore((s) => s.loading);
  const parts = selected ? selected.split("/").filter(Boolean) : [];
  return (
    <div className="flex h-9 shrink-0 items-center justify-between gap-4 border-b border-border bg-bg px-4 text-xs">
      <nav aria-label="Selected path" className="flex min-w-0 items-center gap-1.5 text-muted">
        <span className={parts.length === 0 ? "font-medium text-fg" : undefined}>{rootName}</span>
        {parts.map((p, i) => (
          <span key={`${i}-${p}`} className="flex min-w-0 items-center gap-1.5">
            <span aria-hidden className="text-faint">›</span>
            <span className={i === parts.length - 1 ? "truncate font-medium text-fg" : "truncate"}>{p}</span>
          </span>
        ))}
        {selected && model && !model.nodes.has(selected) && <span className="text-faint">(not in this comparison)</span>}
      </nav>
      <span className="shrink-0 text-muted" aria-live="polite">{summary ? `${summary.files} changed` : loading ? "Loading…" : ""}</span>
    </div>
  );
}

function Skeleton() {
  // Suggests the horizontal hierarchy without inventing names or statuses.
  const col = (n: number, indent: number) => Array.from({ length: n }, (_, i) => (
    <div key={`${indent}-${i}`} className="h-10 w-[200px] animate-pulse rounded-card border border-border bg-soft" style={{ marginLeft: indent * 56, opacity: 1 - indent * 0.2 }} />
  ));
  return (
    <div className="canvas-dots h-full flex-1 bg-canvas p-12" role="status" aria-label="Loading the repository tree" aria-busy="true">
      <div className="flex gap-12">
        <div className="flex flex-col gap-4">{col(1, 0)}</div>
        <div className="flex flex-col gap-4">{col(3, 0)}</div>
        <div className="flex flex-col gap-4 pt-14">{col(4, 0)}</div>
      </div>
    </div>
  );
}

function Centered({ icon, title, children }: { icon?: React.ReactNode; title: string; children?: React.ReactNode }) {
  return (
    <div className="grid h-full flex-1 place-items-center bg-canvas p-8">
      <div className="max-w-sm text-center">
        {icon && <div className="mb-3 flex justify-center text-faint">{icon}</div>}
        <p className="text-sm font-medium">{title}</p>
        {children && <div className="mt-2 space-y-3 text-xs text-muted">{children}</div>}
      </div>
    </div>
  );
}

export function CanvasArea() {
  const info = useProjectStore((s) => s.info);
  const picker = useProjectPicker();
  const { model, vis } = useTreeView();
  const s = useGitTreeStore();
  const log = useVersionsStore((v) => v.log);
  const data = s.data;

  if (!info) {
    return (
      <Centered icon={<FolderGit2 size={30} />} title="No repository">
        <p>Open a project to see its Git changes.</p>
        <Button onClick={() => void picker.openExisting?.()}>Select a repository</Button>
      </Centered>
    );
  }
  if (!data) {
    if (s.error) {
      return (
        <Centered icon={<AlertTriangle size={28} />} title="Could not load the comparison">
          <p className="break-words">{s.error}</p>
          <Button onClick={() => void s.refresh()}><RotateCw size={13} /> Retry</Button>
        </Centered>
      );
    }
    return <Skeleton />;
  }
  if (!model || !vis) return <Skeleton />;

  const noChanges = data.entries.filter((e) => e.status !== "ignored").length === 0;
  const headToWork = s.base === "HEAD" && s.target === REF_WORKING_TREE && !s.mergeBase;
  const hasPrev = (log[0]?.parents.length ?? 0) > 0;
  const hasFiles = model.nodes.size > 1;

  const empty = noChanges && (
    <div role="status" className="tone-info tone-chip pointer-events-auto mx-auto flex max-w-md items-center gap-3 rounded-card px-3 py-2 text-xs">
      <div className="min-w-0 flex-1">
        <p className="font-semibold">{headToWork ? "No changes between HEAD and Working Tree" : "No differences in this comparison"}</p>
        <p className="opacity-80">{refLabel(s.base)} → {refLabel(s.target)}</p>
      </div>
      {headToWork && hasPrev
        ? <Button size="sm" onClick={() => s.setComparison({ base: "HEAD~1", target: "HEAD", mergeBase: false })}>HEAD~1 → HEAD</Button>
        : !headToWork && <Button size="sm" onClick={s.swap}>Swap references</Button>}
    </div>
  );

  const nothingToDraw = (s.onlyChanged && noChanges) || !hasFiles;
  const noMatch = vis.searching && vis.matches.size === 0;

  return (
    <div className="relative flex min-h-0 flex-1 flex-col">
      {s.viewMode === "list" ? <ChangesList /> : nothingToDraw ? (
        <Centered title={hasFiles ? (headToWork ? "No changes between HEAD and Working Tree" : "No differences in this comparison") : "This snapshot has no files"}>
          {hasFiles && <p>Turn off “Only changed” to see the whole tree.</p>}
          {hasFiles && (headToWork && hasPrev
            ? <Button onClick={() => s.setComparison({ base: "HEAD~1", target: "HEAD", mergeBase: false })}>HEAD~1 → HEAD</Button>
            : !headToWork && <Button onClick={s.swap}>Swap references</Button>)}
        </Centered>
      ) : <TreeCanvas />}
      {(empty || noMatch || s.notice) && s.viewMode === "tree" && !nothingToDraw && (
        <div className="pointer-events-none absolute inset-x-0 top-3 z-10 flex flex-col items-center gap-2 px-4">
          {empty}
          {noMatch && (
            <div role="status" className="pointer-events-auto flex items-center gap-3 rounded-card border border-border bg-card px-3 py-2 text-xs">
              <span>No match for “{s.query}”.</span><Button size="sm" onClick={() => s.setQuery("")}>Clear search</Button>
            </div>
          )}
          {s.notice && <div role="status" className="pointer-events-auto rounded-card border border-border bg-card px-3 py-2 text-xs text-muted">{s.notice}</div>}
        </div>
      )}
      <Eyebrow className="sr-only">{pluralize(data.entries.length, "entry", "entries")}</Eyebrow>
    </div>
  );
}
