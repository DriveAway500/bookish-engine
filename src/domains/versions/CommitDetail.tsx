import { useMemo, useState } from "react";
import { FolderInput, RotateCcw } from "lucide-react";
import { useProjectStore, useVersionsStore, type CanvasDiff } from "@/state";
import { useOpenFile, useParallelVersion } from "@/hooks";
import { Avatar, Spinner } from "@/shared/ui/misc";
import { Button } from "@/shared/ui/button";
import { fullDate } from "@/lib/time";
import { cn } from "@/lib/utils";
import { DiffView } from "./DiffView";
import { useConfirmedRestore } from "./useConfirmedRestore";
import { parseUnifiedDiff } from "@/lib/diff";
import { basename, isMarkdown } from "@/lib/paths";

type Tab = "text" | "canvas" | "files";

const isJson = (path: string) => path.toLowerCase().endsWith(".json");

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
  const restore = useConfirmedRestore();
  const [tab, setTab] = useState<Tab>("text");
  const [only, setOnly] = useState<string | null>(null);

  const files = useMemo(() => diff?.files ?? [], [diff]);
  // Each diff is parsed exactly once and shared by the header totals, the Files tab and DiffView.
  const parsed = useMemo(() => new Map(files.map((f) => [f.path, parseUnifiedDiff(f.textual)])), [files]);
  const totals = useMemo(() => {
    let a = 0, r = 0;
    for (const p of parsed.values()) { a += p.wordsAdded; r += p.wordsRemoved; }
    return { a, r };
  }, [parsed]);

  if (!commit || !selectedId) return <div className="flex h-full items-center justify-center text-muted">Select a commit</div>;
  const mdFiles = files.filter((f) => isMarkdown(f.path));
  const jsonFiles = files.filter((f) => isJson(f.path));
  const shown = only ? mdFiles.filter((f) => f.path === only) : mdFiles;
  const historicalFile = only && isMarkdown(only) ? only : files.find((file) => isMarkdown(file.path))?.path;

  return (
    <section className="flex h-full min-w-0 flex-col bg-bg" aria-label="Commit detail">
      <div className="shrink-0 border-b border-border px-7 pb-5 pt-6">
        <div className="flex items-center justify-between text-[10.5px] uppercase tracking-[0.12em] text-faint">
          <span>{compareId ? "Comparing commits" : "Commit"}</span>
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
          <Button onClick={() => void parallel.openFolder(commit.id)}><FolderInput size={14} /> Open in worktree</Button>
          <Button onClick={() => void parallel.openFileAtVersion(commit.id, historicalFile ?? "")} disabled={!historicalFile}>Open file at commit</Button>
          <Button onClick={() => restore(commit.id)}><RotateCcw size={14} /> Restore</Button>
        </div>
      </div>

      <div className="flex h-11 shrink-0 items-center border-b border-border px-7">
        <div className="flex h-full gap-6" role="tablist">
          {(["text", "canvas", "files"] as Tab[]).map((t) => (
            <button key={t} role="tab" aria-selected={tab === t} onClick={() => setTab(t)} className={cn("relative flex h-full items-center gap-1.5 text-[13px] capitalize", tab === t ? "font-medium text-accent" : "text-muted hover:text-fg")}>
              {t}{t === "files" && <span className="text-[11px] text-faint">{files.length}</span>}
              {tab === t && <span className="absolute inset-x-0 bottom-0 h-[2px] bg-accent" />}
            </button>
          ))}
        </div>
      </div>

      <div className="scroll-y min-h-0 flex-1 px-7 py-4">
        {!compareId && (
          <div className="mb-3 inline-flex rounded-input border border-border p-0.5 text-[11px]" role="group" aria-label="Diff base">
            {(["commit", "current"] as const).map((m) => (
              <button key={m} onClick={() => void useVersionsStore.getState().setDiffMode(m)} className={cn("rounded px-2.5 py-1", mode === m ? "bg-soft font-medium text-accent" : "text-muted hover:text-fg")}>
                {m === "commit" ? "Parent → Commit" : "Commit → Working tree"}
              </button>
            ))}
          </div>
        )}
        {loading && <div className="py-6"><Spinner /></div>}
        {!loading && isRoot && <p className="py-4 text-muted">Initial commit.</p>}
        {!loading && !isRoot && files.length === 0 && <p className="py-4 text-muted">No changes.</p>}

        {!loading && tab === "text" && (
          <div className="space-y-4">
            {only && <Button size="sm" variant="ghost" onClick={() => setOnly(null)}>Show all files</Button>}
            {shown.map((f) => <DiffView key={f.path} file={f} diff={parsed.get(f.path)!} onOpen={(p) => void openFile(p)} />)}
            {!isRoot && files.length > 0 && mdFiles.length === 0 && <p className="py-4 text-muted">No Markdown changes.</p>}
          </div>
        )}
        {!loading && tab === "canvas" && <CanvasChanges diffs={jsonFiles.flatMap((f) => (f.canvas ? [f.canvas] : []))} />}
        {!loading && tab === "files" && (
          <ul className="divide-y divide-border rounded-card border border-border bg-card">
            {files.map((f) => {
              const p = parsed.get(f.path)!;
              return (
                <li key={f.path}>
                  <button
                    disabled={!isMarkdown(f.path) && !isJson(f.path)}
                    onClick={() => { if (isMarkdown(f.path)) { setOnly(f.path); setTab("text"); } else { setTab("canvas"); } }}
                    className="flex w-full items-center gap-2 px-3 py-2.5 text-left hover:bg-hover disabled:cursor-default disabled:hover:bg-transparent"
                  >
                    <span className="font-mono text-xs">{f.path}</span>
                    <span className="ml-auto font-mono text-[11px] text-muted">+{p.additions} −{p.deletions}</span>
                  </button>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </section>
  );
}

function CanvasChanges({ diffs }: { diffs: CanvasDiff[] }) {
  if (diffs.length === 0) return <p className="py-4 text-muted">No canvas changes.</p>;
  const moved = diffs.flatMap((d) => d.moved), added = diffs.flatMap((d) => d.added_pieces), removed = diffs.flatMap((d) => d.removed_pieces);
  const ca = diffs.flatMap((d) => d.connections_added), cr = diffs.flatMap((d) => d.connections_removed);
  return (
    <div className="space-y-4">
      {moved.length > 0 && <MovedPreview moved={moved} />}
      <ul className="space-y-1 text-[13px]">
        {added.map((p) => <li key={"a" + p} className="text-add-fg">+ {p}</li>)}
        {removed.map((p) => <li key={"r" + p} className="text-del-fg">− {p}</li>)}
        {moved.map((m) => <li key={"m" + m.path} className="text-muted">↔ {m.path}</li>)}
        {ca.map((c) => <li key={"ca" + c.id} className="text-add-fg">+ {basename(c.from)} → {basename(c.to)} {c.label && `“${c.label}”`}</li>)}
        {cr.map((c) => <li key={"cr" + c.id} className="text-del-fg">− {basename(c.from)} → {basename(c.to)}</li>)}
      </ul>
    </div>
  );
}

function MovedPreview({ moved }: { moved: CanvasDiff["moved"] }) {
  const pts = moved.flatMap((m) => [m.from, m.to]);
  const xs = pts.map((p) => p[0]), ys = pts.map((p) => p[1]);
  const x0 = Math.min(...xs), y0 = Math.min(...ys);
  const w = Math.max(...xs) - x0 + 160, h = Math.max(...ys) - y0 + 88;
  return (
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
  );
}
