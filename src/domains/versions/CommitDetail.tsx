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
import { isInternalAppFile } from "./fileVisibility";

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
  // Metadata under .mosaicplus remains part of Git commits, but is not shown as document content.
  const visibleFiles = useMemo(() => files.filter((file) => !isInternalAppFile(file.path)), [files]);
  // Parse visible text diffs once; the same results power word totals and file details.
  const parsed = useMemo(
    () => new Map(visibleFiles.map((file) => [file.path, parseUnifiedDiff(file.textual)])),
    [visibleFiles],
  );
  const mdFiles = useMemo(() => visibleFiles.filter((file) => isMarkdown(file.path)), [visibleFiles]);
  // Canvas layout diffs are stored in JSON metadata under .mosaicplus. Keep those
  // records available to the Canvas tab while hiding them from Text, Files and totals.
  const canvasDiffs = useMemo(
    () => files.filter((file) => isJson(file.path)).flatMap((file) => (file.canvas ? [file.canvas] : [])),
    [files],
  );
  // Word totals represent manuscript text only. Canvas and application JSON are not prose.
  const totals = useMemo(() => {
    let added = 0;
    let removed = 0;
    for (const file of mdFiles) {
      const result = parsed.get(file.path);
      if (!result) continue;
      added += result.wordsAdded;
      removed += result.wordsRemoved;
    }
    return { added, removed };
  }, [mdFiles, parsed]);

  if (!commit || !selectedId) {
    return <div className="flex h-full items-center justify-center text-muted">Select a commit</div>;
  }

  const shown = only ? mdFiles.filter((file) => file.path === only) : mdFiles;
  const historicalFile = only && isMarkdown(only)
    ? only
    : mdFiles[0]?.path;

  return (
    <section className="flex h-full min-w-0 flex-col bg-bg" aria-label="Commit detail">
      <div className="shrink-0 border-b border-border px-7 pb-5 pt-6">
        <div className="flex items-center justify-between text-[10.5px] uppercase tracking-[0.12em] text-faint">
          <span>{compareId ? "Comparing commits" : "Commit"}</span>
          <span className="flex items-center gap-2 font-mono normal-case tracking-normal">
            {commit.parents.length > 1 && (
              <span className="rounded-full border border-border px-1.5 py-0.5 font-sans text-[10px]">Merge</span>
            )}
            {branch} · {commit.short_id}
          </span>
        </div>
        <h2 className="mt-3 font-serif text-[30px] font-medium leading-tight">{commit.message.split("\n")[0]}</h2>
        <div className="mt-3 flex items-center gap-2 text-xs text-muted">
          <Avatar name={commit.author.name} size={20} />
          <span className="text-fg">{commit.author.name}</span>
          <span>· {fullDate(commit.timestamp)}</span>
        </div>
        {visibleFiles.length > 0 && (
          <div className="mt-2 flex gap-4 text-xs" aria-label="Document change summary">
            <span className="text-muted">
              {visibleFiles.length} {visibleFiles.length === 1 ? "file" : "files"} changed
            </span>
            <span className="text-add-fg">+{totals.added} words</span>
            <span className="text-del-fg">−{totals.removed} words</span>
          </div>
        )}
        <div className="mt-4 flex gap-2">
          <Button onClick={() => void parallel.openFolder(commit.id)}><FolderInput size={14} /> Open in worktree</Button>
          <Button onClick={() => void parallel.openFileAtVersion(commit.id, historicalFile ?? "")} disabled={!historicalFile}>
            Open file at commit
          </Button>
          <Button onClick={() => restore(commit.id)}><RotateCcw size={14} /> Restore</Button>
        </div>
      </div>

      <div className="flex h-11 shrink-0 items-center justify-between gap-4 border-b border-border px-7">
        <div className="flex h-full shrink-0 gap-6" role="tablist" aria-label="Commit changes">
          {(["text", "canvas", "files"] as Tab[]).map((item) => (
            <button
              key={item}
              role="tab"
              aria-selected={tab === item}
              onClick={() => setTab(item)}
              className={cn(
                "relative flex h-full items-center gap-1.5 text-[13px] capitalize",
                tab === item ? "font-medium text-accent" : "text-muted hover:text-fg",
              )}
            >
              {item}
              {item === "files" && <span className="text-[11px] text-faint">{visibleFiles.length}</span>}
              {tab === item && <span className="absolute inset-x-0 bottom-0 h-[2px] bg-accent" />}
            </button>
          ))}
        </div>

        {!compareId && (
          <div className="inline-flex shrink-0 items-center rounded-input border border-border p-0.5 text-[11px]" role="group" aria-label="Diff base">
            {(["commit", "current"] as const).map((item) => (
              <button
                key={item}
                onClick={() => void useVersionsStore.getState().setDiffMode(item)}
                className={cn(
                  "whitespace-nowrap rounded px-2.5 py-1",
                  mode === item ? "bg-soft font-medium text-accent" : "text-muted hover:text-fg",
                )}
              >
                {item === "commit" ? "Parent → Commit" : "Commit → Working tree"}
              </button>
            ))}
          </div>
        )}
      </div>

      <div className="scroll-y min-h-0 flex-1 px-7 py-4">
        {loading ? (
          <div className="flex justify-center py-6"><Spinner /></div>
        ) : (
          <>
            {isRoot && (
              (tab === "text" && mdFiles.length > 0) ||
              (tab === "canvas" && canvasDiffs.length > 0) ||
              (tab === "files" && visibleFiles.length > 0)
            ) && <p className="mb-3 text-xs text-muted">Initial commit.</p>}

            {tab === "text" && (
              mdFiles.length === 0 ? (
                <p className="py-6 text-center text-sm text-muted">
                  {isRoot ? "Initial commit. No Markdown changes." : "No Markdown changes in this commit."}
                </p>
              ) : (
                <div className="space-y-4">
                  {only && <Button size="sm" variant="ghost" onClick={() => setOnly(null)}>Show all files</Button>}
                  {shown.map((file) => (
                    <DiffView
                      key={file.path}
                      file={file}
                      diff={parsed.get(file.path)!}
                      onOpen={(path) => void openFile(path)}
                    />
                  ))}
                  {only && shown.length === 0 && <p className="py-4 text-sm text-muted">This file has no changes in the selected comparison.</p>}
                </div>
              )
            )}

            {tab === "canvas" && <CanvasChanges diffs={canvasDiffs} />}

            {tab === "files" && (
              visibleFiles.length === 0 ? (
                <p className="py-6 text-center text-sm text-muted">
                  {isRoot ? "Initial commit. No document files to display." : "No document files changed in this commit."}
                </p>
              ) : (
                <ul className="divide-y divide-border overflow-hidden rounded-card border border-border bg-card">
                  {visibleFiles.map((file) => {
                    const result = parsed.get(file.path)!;
                    const markdown = isMarkdown(file.path);
                    const json = isJson(file.path);
                    return (
                      <li key={file.path}>
                        <button
                          disabled={!markdown && !json}
                          onClick={() => {
                            if (markdown) {
                              setOnly(file.path);
                              setTab("text");
                            } else {
                              setTab("canvas");
                            }
                          }}
                          className="flex w-full min-w-0 items-center gap-2 px-3 py-2.5 text-left hover:bg-hover disabled:cursor-default disabled:hover:bg-transparent"
                        >
                          <span className="min-w-0 flex-1 truncate font-mono text-xs">{file.path}</span>
                          <span className="shrink-0 font-mono text-[11px] text-muted">+{result.additions} −{result.deletions}</span>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              )
            )}
          </>
        )}
      </div>
    </section>
  );
}

function CanvasChanges({ diffs }: { diffs: CanvasDiff[] }) {
  if (diffs.length === 0) return <p className="py-6 text-center text-sm text-muted">No canvas changes in this commit.</p>;
  const moved = diffs.flatMap((diff) => diff.moved);
  const added = diffs.flatMap((diff) => diff.added_pieces);
  const removed = diffs.flatMap((diff) => diff.removed_pieces);
  const connectionsAdded = diffs.flatMap((diff) => diff.connections_added);
  const connectionsRemoved = diffs.flatMap((diff) => diff.connections_removed);

  return (
    <div className="space-y-4">
      {moved.length > 0 && <MovedPreview moved={moved} />}
      <ul className="space-y-1 text-[13px]">
        {added.map((piece) => <li key={`a${piece}`} className="text-add-fg">+ {piece}</li>)}
        {removed.map((piece) => <li key={`r${piece}`} className="text-del-fg">− {piece}</li>)}
        {moved.map((move) => <li key={`m${move.path}`} className="text-muted">↔ {move.path}</li>)}
        {connectionsAdded.map((connection) => (
          <li key={`ca${connection.id}`} className="text-add-fg">
            + {basename(connection.from)} → {basename(connection.to)} {connection.label && `“${connection.label}”`}
          </li>
        ))}
        {connectionsRemoved.map((connection) => (
          <li key={`cr${connection.id}`} className="text-del-fg">
            − {basename(connection.from)} → {basename(connection.to)}
          </li>
        ))}
      </ul>
    </div>
  );
}

function MovedPreview({ moved }: { moved: CanvasDiff["moved"] }) {
  const points = moved.flatMap((move) => [move.from, move.to]);
  const xs = points.map((point) => point[0]);
  const ys = points.map((point) => point[1]);
  const x0 = Math.min(...xs);
  const y0 = Math.min(...ys);
  const width = Math.max(...xs) - x0 + 160;
  const height = Math.max(...ys) - y0 + 88;

  return (
    <svg
      viewBox={`${x0 - 20} ${y0 - 20} ${width} ${height}`}
      className="h-52 w-full rounded-card border border-border bg-canvas"
      aria-label="Moved pieces"
    >
      {moved.map((move) => (
        <g key={move.path}>
          <rect x={move.from[0]} y={move.from[1]} width="120" height="48" rx="6" fill="none" stroke="var(--faint)" strokeDasharray="4 4" />
          <line
            x1={move.from[0] + 60}
            y1={move.from[1] + 24}
            x2={move.to[0] + 60}
            y2={move.to[1] + 24}
            stroke="var(--accent)"
            strokeWidth="1.5"
          />
          <rect x={move.to[0]} y={move.to[1]} width="120" height="48" rx="6" fill="var(--soft)" stroke="var(--accent)" />
          <text x={move.to[0] + 8} y={move.to[1] + 28} fontSize="12" fill="var(--fg)">{basename(move.path)}</text>
        </g>
      ))}
    </svg>
  );
}
