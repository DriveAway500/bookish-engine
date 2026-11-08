import { useMemo, useState } from "react";
import { FolderInput, Lock, RotateCcw } from "lucide-react";
import { useProjectStore, useVersionsStore, type CanvasDiff } from "@/state";
import { useOpenFile, useParallelVersion, useFileOps, useRestoreVersion } from "@/hooks";
import { Avatar, Spinner } from "@/shared/ui/misc";
import { Button } from "@/shared/ui/button";
import { fullDate } from "@/lib/time";
import { cn } from "@/lib/utils";
import { DiffView } from "./DiffView";
import { parseUnifiedDiff } from "@/lib/diff";
import { basename, isMarkdown } from "@/lib/paths";

type Tab = "text" | "canvas" | "files";

export function CommitDetail() {
  const selectedId = useVersionsStore((s) => s.selectedId);
  const compareId = useVersionsStore((s) => s.compareId);
  const commit = useVersionsStore((s) => s.log.find((c) => c.id === s.selectedId) ?? null);
  const diff = useVersionsStore((s) => s.diff);
  const loading = useVersionsStore((s) => s.loadingDiff);
  const isRoot = useVersionsStore((s) => s.isRoot);
  const mode = useVersionsStore((s) => s.diffMode);
  const branch = useProjectStore((s) => s.info?.branch ?? "main");
  const openFile = useOpenFile();
  const parallel = useParallelVersion();
  const restoreVersion = useRestoreVersion();
  const ops = useFileOps();
  const [tab, setTab] = useState<Tab>("text");
  const [only, setOnly] = useState<string | null>(null);

  const totals = useMemo(() => {
    let a = 0, r = 0;
    for (const f of diff?.files ?? []) { const p = parseUnifiedDiff(f.textual); a += p.wordsAdded; r += p.wordsRemoved; }
    return { a, r };
  }, [diff]);

  if (!commit || !selectedId) return <div className="flex h-full items-center justify-center text-muted">Select a version to see what changed</div>;
  const files = diff?.files ?? [];
  const shown = only ? files.filter((f) => f.path === only) : files;
  const historicalFile = only && isMarkdown(only) ? only : files.find((file) => isMarkdown(file.path))?.path;

  return (
    <section className="flex h-full min-w-0 flex-col bg-bg" aria-label="Version detail">
      <div className="shrink-0 border-b border-border px-7 pb-5 pt-6">
        <div className="flex items-center justify-between text-[10.5px] uppercase tracking-[0.12em] text-faint">
          <span>{compareId ? "Comparing two versions" : "Selected version"}</span>
          <span className="flex items-center gap-2 font-mono normal-case tracking-normal">{commit.parents.length > 1 && <span className="rounded-full border border-border px-1.5 py-0.5 font-sans text-[10px]">Merge</span>}{branch} · {commit.short_id}</span>
        </div>
        <h2 className="mt-3 font-serif text-[30px] font-medium leading-tight">{commit.message.split("\n")[0]}</h2>
        <div className="mt-3 flex items-center gap-2 text-xs text-muted">
          <Avatar name={commit.author.name} size={20} />
          <span className="text-fg">{commit.author.name}</span><span>· {fullDate(commit.timestamp)}</span>
        </div>
        <div className="mt-2 flex gap-4 text-xs">
          <span className="text-muted">{files.length} file{files.length === 1 ? "" : "s"} changed</span>
          <span className="text-add-fg">+{totals.a} words</span><span className="text-del-fg">−{totals.r} words</span>
        </div>
        <div className="mt-4 flex gap-2">
          <Button onClick={() => void parallel.openFolder(commit.id)}><FolderInput size={14} /> Open as parallel folder</Button>
          <Button onClick={() => void parallel.openFileAtVersion(commit.id, historicalFile ?? "")} disabled={!historicalFile}><Lock size={14} /> Open file at this version</Button>
          <Button onClick={() => { if (window.confirm("Your working folder will match this version. Nothing is committed and HEAD does not move. A safety snapshot of your current work is saved. Create a new version to keep it.")) void restoreVersion(commit.id); }}><RotateCcw size={14} /> Restore this version</Button>
        </div>
      </div>

      <div className="flex h-11 shrink-0 items-center justify-between border-b border-border px-7">
        <div className="flex h-full gap-6" role="tablist">
          {(["text", "canvas", "files"] as Tab[]).map((t) => (
            <button key={t} role="tab" aria-selected={tab === t} onClick={() => setTab(t)} className={cn("relative flex h-full items-center gap-1.5 text-[13px] capitalize", tab === t ? "font-medium text-accent" : "text-muted hover:text-fg")}>
              {t}{t === "files" && <span className="text-[11px] text-faint">{files.length}</span>}
              {tab === t && <span className="absolute inset-x-0 bottom-0 h-[2px] bg-accent" />}
            </button>
          ))}
        </div>
        <span className="flex items-center gap-1 text-[11px] text-muted"><Lock size={11} /> Read-only comparison</span>
      </div>

      <div className="scroll-y min-h-0 flex-1 px-7 py-4">
        {!compareId && (
          <div className="mb-3 inline-flex rounded-input border border-border p-0.5 text-[11px]" role="group" aria-label="Comparison base">
            {(["commit", "current"] as const).map((m) => (
              <button key={m} onClick={() => void useVersionsStore.getState().setDiffMode(m)} className={cn("rounded px-2.5 py-1", mode === m ? "bg-soft font-medium text-accent" : "text-muted hover:text-fg")}>
                {m === "commit" ? "This version's changes" : "Selected version → Current file"}
              </button>
            ))}
          </div>
        )}
        {loading && <div className="py-6"><Spinner /></div>}
        {!loading && isRoot && <p className="py-4 text-muted">This is where the project began; there is nothing earlier to compare.</p>}
        {!loading && !isRoot && files.length === 0 && <p className="py-4 text-muted">No differences.</p>}

        {!loading && tab === "text" && (
          <div className="space-y-4">
            {only && <Button size="sm" variant="ghost" onClick={() => setOnly(null)}>Show all files</Button>}
            {shown.map((f) => <DiffView key={f.path} file={f} onOpen={(p) => void openFile(p)} />)}
            {shown[0] && <button onClick={() => void ops.viewHistory(shown[0].path)} className="text-xs text-muted hover:text-fg">View history of this piece</button>}
          </div>
        )}
        {!loading && tab === "canvas" && <CanvasChanges diffs={files.flatMap((f) => (f.canvas ? [f.canvas] : []))} />}
        {!loading && tab === "files" && (
          <ul className="divide-y divide-border rounded-card border border-border bg-card">
            {files.map((f) => (
              <li key={f.path}>
                <button onClick={() => { setOnly(f.path); setTab("text"); }} className="flex w-full items-center gap-2 px-3 py-2.5 text-left hover:bg-hover">
                  <span className="font-mono text-xs">{f.path}</span>
                  <span className="ml-auto font-mono text-[11px] text-muted">{(() => { const p = parseUnifiedDiff(f.textual); return `+${p.additions} −${p.deletions}`; })()}</span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}

function CanvasChanges({ diffs }: { diffs: CanvasDiff[] }) {
  if (diffs.length === 0) return <p className="py-4 text-muted">The canvas layout did not change.</p>;
  const moved = diffs.flatMap((d) => d.moved), added = diffs.flatMap((d) => d.added_pieces), removed = diffs.flatMap((d) => d.removed_pieces);
  const ca = diffs.flatMap((d) => d.connections_added), cr = diffs.flatMap((d) => d.connections_removed);
  const all = moved.flatMap((m) => [m.from, m.to]);
  const xs = all.map((p) => p[0]), ys = all.map((p) => p[1]);
  const x0 = Math.min(0, ...xs), y0 = Math.min(0, ...ys), w = Math.max(400, ...xs) - x0 + 80, h = Math.max(240, ...ys) - y0 + 80;
  return (
    <div className="space-y-4">
      {moved.length > 0 && (
        <svg viewBox={`${x0 - 20} ${y0 - 20} ${w} ${h}`} className="h-52 w-full rounded-card border border-border bg-canvas" aria-label="Moved pieces">
          {moved.map((m) => (
            <g key={m.path}>
              <rect x={m.from[0]} y={m.from[1]} width="120" height="48" rx="6" fill="none" stroke="var(--faint)" strokeDasharray="4 4" />
              <line x1={m.from[0] + 60} y1={m.from[1] + 24} x2={m.to[0] + 60} y2={m.to[1] + 24} stroke="var(--accent)" strokeWidth="1.5" />
              <rect x={m.to[0]} y={m.to[1]} width="120" height="48" rx="6" fill="var(--soft)" stroke="var(--accent)" />
              <text x={m.to[0] + 8} y={m.to[1] + 28} fontSize="12" fill="var(--fg)">{basename(m.path)}</text>
            </g>
          ))}
        </svg>
      )}
      <ul className="space-y-1 text-[13px]">
        {added.map((p) => <li key={"a" + p} className="text-add-fg">+ piece {p}</li>)}
        {removed.map((p) => <li key={"r" + p} className="text-del-fg">− piece {p}</li>)}
        {moved.map((m) => <li key={"m" + m.path} className="text-muted">↔ {m.path} moved</li>)}
        {ca.map((c) => <li key={"ca" + c.id} className="text-add-fg">+ connection {basename(c.from)} → {basename(c.to)} {c.label && `“${c.label}”`}</li>)}
        {cr.map((c) => <li key={"cr" + c.id} className="text-del-fg">− connection {basename(c.from)} → {basename(c.to)}</li>)}
      </ul>
    </div>
  );
}
