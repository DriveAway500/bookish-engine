import { useCallback, useEffect, useMemo, useState } from "react";
import { AlertTriangle, ChevronDown, ChevronLeft, ChevronRight, ExternalLink, Loader2, RotateCw } from "lucide-react";
import { gitApi } from "@/backend";
import { toast } from "sonner";
import type { CompareRequest, FileComparison, TreeChange } from "@/backend/types";
import { useEditorStore, useGitTreeStore, isViewed, type Tab } from "@/state";
import { useOpenFile } from "@/hooks";
import { Button } from "@/shared/ui/button";
import { DiffView } from "@/domains/versions/DiffView";
import { diffPathOf } from "@/domains/gittree/actions";
import { AreaMarks, CopyButton, LineStats, StatusGlyph } from "@/domains/gittree/parts";
import { areaText, KIND_LABEL, STATUS } from "@/domains/gittree/statuses";
import { refLabel } from "@/domains/gittree/refs";
import { parseUnifiedDiff } from "@/lib/diff";
import { formatBytes } from "@/lib/format";

/** Diff of one file of the Git Tree comparison, with the metadata the canvas no longer shows. */
export function GitDiffView({ tab }: { tab: Tab }) {
  const path = tab.git?.path ?? "";
  const request = tab.git?.request;
  const generation = useGitTreeStore((s) => s.generation);
  const [file, setFile] = useState<FileComparison | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const key = request ? JSON.stringify(request) : "";

  // Loading never blocks the tree: it runs here, in the editor. The newest request wins.
  useEffect(() => {
    if (!request) return;
    let live = true;
    setLoading(true);
    setError(null);
    gitApi.compareFile(request, path).then(
      (f) => { if (live) { setFile(f); setLoading(false); } },
      (e) => { if (live) { setError(e instanceof Error ? e.message : String(e)); setLoading(false); } },
    );
    return () => { live = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [path, key, generation, attempt]);

  // A previous file must never pass for the current one.
  const current = file && (file.change.path === path || file.change.old_path === path) ? file : null;

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <DiffHeader path={path} change={current?.change ?? null} file={current} request={request} />
      <div className="scroll-y min-h-0 flex-1 px-5 py-4">
        {loading && !current && <p className="flex items-center gap-2 text-sm text-muted" role="status"><Loader2 size={14} className="animate-spin" /> Loading diff…</p>}
        {error && (
          <div role="alert" className="tone-danger tone-chip max-w-xl rounded-card px-3 py-2 text-xs">
            <p className="flex items-start gap-1.5"><AlertTriangle size={13} className="mt-0.5 shrink-0" /><span className="break-words">{error}</span></p>
            <p className="mt-1 opacity-80">This file may no longer differ in the comparison, or the comparison changed.</p>
            <Button size="sm" className="mt-2" onClick={() => setAttempt((n) => n + 1)}><RotateCw size={12} /> Retry</Button>
          </div>
        )}
        {current && <DiffBody file={current} />}
      </div>
    </div>
  );
}

function DiffHeader({ path, change, file, request }: { path: string; change: TreeChange | null; file: FileComparison | null; request: CompareRequest | undefined }) {
  const viewedMap = useGitTreeStore((s) => s.viewed);
  const order = useGitTreeStore((s) => s.data?.entries);
  const viewed = !!change && isViewed(viewedMap, change.path, change.fingerprint);

  const changed = useMemo(() => (order ?? []).filter((e) => e.status !== "ignored").map((e) => e.path), [order]);
  const step = useCallback((dir: 1 | -1) => {
    if (changed.length === 0) return;
    const i = changed.findIndex((p) => p === (change?.path ?? path));
    const next = changed[(i + dir + changed.length) % changed.length]!;
    if (request) useEditorStore.getState().openGitDiff({ path: next, request });
    useGitTreeStore.getState().select(next);
  }, [changed, change, path, request]);

  return (
    <div className="shrink-0 space-y-2 border-b border-border px-5 py-3">
      <div className="flex items-center gap-2">
        {change && <StatusGlyph status={change.status} />}
        <span className="min-w-0 flex-1 truncate font-mono text-[13px] font-medium" title={path}>{path}</span>
        <CopyButton text={path} label="path" />
        <div className="flex items-center gap-0.5">
          <Button variant="ghost" size="icon" title="Previous change" aria-label="Previous change" disabled={changed.length < 2} onClick={() => step(-1)}><ChevronLeft size={15} /></Button>
          <Button variant="ghost" size="icon" title="Next change" aria-label="Next change" disabled={changed.length < 2} onClick={() => step(1)}><ChevronRight size={15} /></Button>
        </div>
        {change && (
          <label className="flex cursor-pointer items-center gap-1.5 text-xs">
            <input type="checkbox" checked={viewed} onChange={(e) => useGitTreeStore.getState().setViewed(change.path, e.target.checked ? change.fingerprint : null)} className="h-3.5 w-3.5 accent-[var(--accent)]" />
            Viewed
          </label>
        )}
      </div>
      {change && (
        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted">
          <span>{STATUS[change.status].label}{change.similarity !== null ? ` · ${change.similarity}% similar` : ""}</span>
          {(change.staged || change.unstaged) && <span className="flex items-center gap-2"><AreaMarks change={change} /><span className="sr-only">{areaText(change)}</span></span>}
          <LineStats additions={change.additions} deletions={change.deletions} />
          {change.old_path && <span>from <span className="font-mono">{change.old_path}</span></span>}
        </div>
      )}
      {file && (
        <details className="text-[11px] text-muted">
          <summary className="flex cursor-pointer select-none items-center gap-1 hover:text-fg"><ChevronDown size={11} /> Base and Target</summary>
          <dl className="mt-1 grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 font-mono">
            <dt className="font-sans">Base</dt><dd>{refLabel(file.base.spec)}{file.base.short_id ? ` · ${file.base.short_id}` : ""}{change?.old_id ? ` · blob ${change.old_id.slice(0, 10)}` : ""}</dd>
            <dt className="font-sans">Target</dt><dd>{refLabel(file.target.spec)}{file.target.short_id ? ` · ${file.target.short_id}` : ""}{change?.new_id ? ` · blob ${change.new_id.slice(0, 10)}` : ""}</dd>
          </dl>
        </details>
      )}
    </div>
  );
}

function Meta({ k, children }: { k: string; children: React.ReactNode }) {
  return (<div className="grid grid-cols-[8rem_1fr] gap-3 py-1 text-[13px]"><dt className="text-muted">{k}</dt><dd className="min-w-0 break-words font-mono text-[12px]">{children}</dd></div>);
}

function DiffBody({ file }: { file: FileComparison }) {
  const c = file.change;
  const openFile = useOpenFile();
  const ops = { openInExternalEditor: async (p: string) => { await openFile(p); } };
  const parsed = useMemo(() => parseUnifiedDiff(file.textual), [file.textual]);
  const inWorkingTree = c.status !== "deleted" && useGitTreeStore.getState().dataRequest?.target === "@workdir";

  if (c.status === "conflicted") {
    return (
      <div className="tone-danger tone-chip max-w-xl rounded-card px-4 py-3 text-sm">
        <p className="font-semibold">Merge conflict</p>
        <p className="mt-1 text-xs">Git could not combine the two versions of this file. Edit it to resolve the markers, then create a version.</p>
        <Button size="sm" className="mt-3" onClick={() => void ops.openInExternalEditor(c.path)}><ExternalLink size={12} /> Open the file in the editor</Button>
      </div>
    );
  }
  const special = c.binary || c.new_kind === "submodule" || c.old_kind === "submodule" || c.new_kind === "symlink" || c.old_kind === "symlink";
  const meta = special && (
    <dl className="max-w-2xl">
      <Meta k="Type">{c.binary ? "Binary file: no text diff" : KIND_LABEL[c.new_kind ?? c.old_kind ?? "file"]}{c.old_kind && c.new_kind && c.old_kind !== c.new_kind ? ` (was ${KIND_LABEL[c.old_kind].toLowerCase()})` : ""}</Meta>
      {(c.old_size !== null || c.new_size !== null) && <Meta k="Size">{c.old_size !== null ? formatBytes(c.old_size) : "—"} → {c.new_size !== null ? formatBytes(c.new_size) : "—"}</Meta>}
      {(c.old_target !== null || c.new_target !== null) && <Meta k="Link target">{c.old_target ?? "—"} → {c.new_target ?? "—"}</Meta>}
      {(c.old_id || c.new_id) && <Meta k={c.new_kind === "submodule" || c.old_kind === "submodule" ? "Revision" : "Object id"}>{c.old_id?.slice(0, 12) ?? "—"} → {c.new_id?.slice(0, 12) ?? "—"}</Meta>}
      {c.mode_changed && <Meta k="Mode">{c.old_mode?.toString(8)} → {c.new_mode?.toString(8)}</Meta>}
    </dl>
  );
  // Binary files and submodules have no text to show; a symlink's patch is just its target.
  if (c.binary || c.new_kind === "submodule" || c.old_kind === "submodule") return meta;
  return (
    <div className="space-y-4">
      {meta}
      {c.status === "no_net_change" && <p className="tone-muted tone-chip inline-block rounded-card px-3 py-2 text-xs">No net change: the staged and unstaged changes cancel out.</p>}
      {c.status === "type_changed" && <p className="text-xs text-muted">Type changed: {KIND_LABEL[c.old_kind ?? "file"]} → {KIND_LABEL[c.new_kind ?? "file"]}</p>}
      {c.mode_changed && <p className="text-xs text-muted">Mode changed: <span className="font-mono">{c.old_mode?.toString(8)} → {c.new_mode?.toString(8)}</span></p>}
      {c.status === "untracked" && <p className="text-xs text-muted">Untracked: Git does not know this file yet, so it shows as all new.</p>}
      <DiffView file={{ path: c.path, textual: file.textual, canvas: file.canvas }} diff={parsed} onOpen={() => { if (inWorkingTree) void ops.openInExternalEditor(c.path); else toast.info("This version of the file is not in the working tree"); }} />
    </div>
  );
}

export { diffPathOf };
