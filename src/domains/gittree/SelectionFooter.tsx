import { ChevronDown, FileDiff, LocateFixed, ListTree } from "lucide-react";
import { useGitTreeStore, isViewed } from "@/state";
import type { TreeChange } from "@/backend/types";
import { Button } from "@/shared/ui/button";
import { ancestorsOf, changedDescendants, type GNode } from "./model";
import { AreaMarks, CopyButton, CountChips, LineStats, StatusGlyph } from "./parts";
import { diffPathOf, openNodeDiff } from "./actions";
import { areaText, KIND_LABEL, pluralize, STATUS } from "./statuses";
import { useTreeView } from "./useTreeView";

/** Compact selection details anchored at the bottom of the panel. The diff itself opens in the editor. */
export function SelectionFooter() {
  const { model, canvas } = useTreeView();
  const selected = useGitTreeStore((s) => s.selected);
  const notice = useGitTreeStore((s) => s.notice);
  const node = selected !== null ? model?.nodes.get(selected) : undefined;

  if (!node && !notice) return null;
  return (
    <footer className="max-h-[46%] shrink-0 overflow-y-auto border-t border-border bg-bg shadow-[0_-1px_0_var(--border)]" aria-label="Selection">
      {notice && !node && <p role="status" className="px-4 py-3 text-xs text-muted">{notice}</p>}
      {node && (node.kind === "dir" && !node.replacement?.fileChange ? <DirFooter node={node} canvas={canvas} /> : <FileFooter node={node} />)}
    </footer>
  );
}

function Row({ k, children }: { k: string; children: React.ReactNode }) {
  return (<div className="flex items-baseline justify-between gap-3 py-0.5 text-[12px]"><dt className="shrink-0 text-muted">{k}</dt><dd className="min-w-0 truncate text-right">{children}</dd></div>);
}

function FileFooter({ node }: { node: GNode }) {
  const viewedMap = useGitTreeStore((s) => s.viewed);
  const { model } = useTreeView();
  const change: TreeChange | null = node.change ?? node.replacement?.fileChange ?? null;
  const path = node.path;
  const renamedAway = node.renameTo !== null;
  const viewed = !!change && isViewed(viewedMap, path, change.fingerprint);
  const canOpen = diffPathOf(node) !== null;
  const kind = change?.new_kind ?? change?.old_kind ?? node.objectKind;

  return (
    <div className="space-y-2 px-4 py-3">
      <div className="flex items-start gap-2">
        {change && <StatusGlyph status={change.status} />}
        <div className="min-w-0 flex-1">
          <p className="truncate text-[13px] font-semibold" title={node.name}>{node.name}</p>
          <p className="flex items-center gap-1 text-[11px] text-muted"><span className="min-w-0 truncate font-mono" title={path}>{path}</span><CopyButton text={path} label="path" /></p>
        </div>
      </div>
      <dl>
        {change && <Row k="Status">{STATUS[change.status].label}{change.similarity !== null && ` · ${change.similarity}% similar`}</Row>}
        {change && (change.staged || change.unstaged) && (
          <Row k="Staging"><span className="inline-flex items-center gap-2"><AreaMarks change={change} /><span className="sr-only">{areaText(change)}</span></span></Row>
        )}
        {change?.old_path && <Row k="Previous path"><span className="font-mono text-[11px]" title={change.old_path}>{change.old_path}</span></Row>}
        {renamedAway && <Row k="Renamed to"><button type="button" className="font-mono text-[11px] text-accent underline-offset-2 hover:underline" onClick={() => useGitTreeStore.getState().select(node.renameTo)}>{node.renameTo}</button></Row>}
        <Row k="Type">{change?.binary ? "Binary file" : KIND_LABEL[kind]}{change?.old_kind && change.new_kind && change.old_kind !== change.new_kind ? ` (was ${KIND_LABEL[change.old_kind].toLowerCase()})` : ""}{change?.mode_changed ? " · mode changed" : ""}</Row>
        {change && (change.additions !== null || change.deletions !== null) && <Row k="Lines"><LineStats additions={change.additions} deletions={change.deletions} /></Row>}
        {node.replacement && <Row k="Replacement">{node.replacement.from === "file" ? "file → directory" : "directory → file"}</Row>}
      </dl>
      {change && (
        <details className="text-[11px] text-muted">
          <summary className="flex cursor-pointer select-none items-center gap-1 hover:text-fg"><ChevronDown size={11} /> Object ids</summary>
          <dl className="mt-1 space-y-0.5 font-mono">
            {([["Base", change.old_id], ["Target", change.new_id]] as const).map(([k, id]) => (
              <div key={k} className="flex items-center gap-1"><dt className="w-11 shrink-0 font-sans">{k}</dt><dd className="min-w-0 flex-1 truncate" title={id ?? "none"}>{id ? id.slice(0, 12) : "—"}</dd>{id && <CopyButton text={id} label={`${k.toLowerCase()} id`} />}</div>
            ))}
          </dl>
        </details>
      )}
      <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
        {change ? (
          <label className="flex cursor-pointer items-center gap-2 text-[12px]">
            <input type="checkbox" checked={viewed} onChange={(e) => useGitTreeStore.getState().setViewed(path, e.target.checked ? change.fingerprint : null)} className="h-3.5 w-3.5 accent-[var(--accent)]" />
            Viewed
          </label>
        ) : <span />}
        <Button size="sm" disabled={!canOpen} onClick={() => openNodeDiff(node)}><FileDiff size={13} /> Open diff in editor</Button>
      </div>
      {node.replacement && model && (
        <Button size="sm" variant="ghost" className="w-full justify-center" onClick={() => { useGitTreeStore.getState().openPath([node.path]); }}>
          <ListTree size={13} /> View both sides: expand the directory
        </Button>
      )}
    </div>
  );
}

function DirFooter({ node, canvas }: { node: GNode; canvas: ReturnType<typeof useTreeView>["canvas"] }) {
  const { model } = useTreeView();
  const explicit = useGitTreeStore((s) => s.expanded);
  const descendants = model ? changedDescendants(model, node.path).slice(0, 400) : [];
  const isRoot = node.path === "";
  const expanded = isRoot || (explicit[node.path] ?? node.changed > 0);
  const st = useGitTreeStore.getState;
  return (
    <div className="space-y-2 px-4 py-3">
      <div className="min-w-0">
        <p className="truncate text-[13px] font-semibold" title={node.name}>{node.name}</p>
        <p className="flex items-center gap-1 text-[11px] text-muted"><span className="min-w-0 truncate font-mono">{node.path || "(repository root)"}</span>{node.path && <CopyButton text={node.path} label="path" />}</p>
      </div>
      <dl>
        <Row k="Files">{pluralize(node.files, "file")}{node.ghost ? " (all deleted)" : ""}</Row>
        <Row k="Changed">{node.changed}</Row>
        {(node.additions > 0 || node.deletions > 0) && <Row k="Lines"><LineStats additions={node.additions} deletions={node.deletions} /></Row>}
      </dl>
      <CountChips counts={node.counts} className="flex-wrap" />
      {descendants.length > 0 && (
        <ul aria-label="Changed files in this directory" className="scroll-y max-h-32 rounded-card border border-border">
          {descendants.map((d) => {
            const c = d.change ?? d.replacement!.fileChange!;
            const rel = node.path ? d.path.slice(node.path.length + 1) : d.path;
            return (
              <li key={d.path}>
                <button
                  type="button"
                  className="flex w-full items-center gap-2 px-2 py-1 text-left text-[12px] hover:bg-hover"
                  onClick={() => {
                    if (model) st().openPath(ancestorsOf(model, d.path));
                    st().select(d.path);
                    requestAnimationFrame(() => canvas.current?.center(d.path));
                  }}
                >
                  <StatusGlyph status={c.status} size="sm" />
                  <span className="min-w-0 flex-1 truncate font-mono" title={d.path}>{rel}</span>
                </button>
              </li>
            );
          })}
        </ul>
      )}
      <div className="flex gap-1.5">
        {!isRoot && <Button size="sm" variant="ghost" onClick={() => st().toggle(node.path, !expanded)}>{expanded ? "Collapse" : "Expand"}</Button>}
        <Button size="sm" variant="ghost" onClick={() => canvas.current?.center(node.path)}><LocateFixed size={13} /> Focus in canvas</Button>
      </div>
    </div>
  );
}
