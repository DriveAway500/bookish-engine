import { FileText, Image as ImageIcon } from "lucide-react";
import { useBookStore, useEditorStore, type ExportWarning } from "@/state";
import { useOpenFile, useUnversioned } from "@/hooks";
import { StatusDot } from "@/shared/ui/misc";
import { basename, dirname, isImage } from "@/lib/paths";
import { cn } from "@/lib/utils";

export function ReadingOrder({ selectedOccurrence, onSelectOccurrence }: {
  selectedOccurrence: number | null;
  onSelectOccurrence: (index: number) => void;
}) {
  const order = useBookStore((s) => s.readingOrder);
  const loading = useBookStore((s) => s.orderLoading);
  const warnings = useBookStore((s) => s.orderWarnings);

  return (
    <aside className="flex h-full min-w-0 flex-col bg-bg" aria-label="Reading order">
      <div className="flex h-12 shrink-0 items-center justify-between px-4">
        <h2 className="text-[13px] font-semibold">Reading order</h2>
      </div>
      <div className="scroll-y min-h-0 flex-1 px-2.5 pb-3">
        {warnings.length > 0 && (
          <ul className="mb-2 space-y-1 px-2" aria-label="Graph warnings">
            {warnings.map((warning, index) => <li key={`${warning.kind}-${index}`} className="text-[11px] text-muted">{warningLabel(warning)}</li>)}
          </ul>
        )}
        <ul>{order.map((path, index) => <Row key={`${path}:${index}`} path={path} index={index} selected={selectedOccurrence === index} onSelect={() => onSelectOccurrence(index)} />)}</ul>
        {order.length === 0 && <p className="px-3 py-6 text-center text-muted">{loading ? "Generating reading order…" : "No Markdown pieces in this graph."}</p>}
      </div>
      <div className="shrink-0 px-4 pb-4 pt-2 text-[11px] text-muted">
        <p>{order.length} item occurrence{order.length === 1 ? "" : "s"} in manuscript</p>
      </div>
    </aside>
  );
}

function warningLabel(warning: ExportWarning): string {
  switch (warning.kind) {
    case "branch": return `${basename(warning.path)} branches to ${warning.targets.map(basename).join(", ")}.`;
    case "merge": return `${warning.sources.map(basename).join(", ")} converge at ${basename(warning.path)}.`;
    case "disconnected_components": return `Separate connected sections: ${warning.roots.map(basename).join(", ")}.`;
    case "cycle_broken": return `A connection cycle was broken near ${basename(warning.path)}.`;
    case "missing_document": return `${basename(warning.path)} is missing and was skipped.`;
    case "skipped_non_markdown": return `${basename(warning.path)} is not Markdown and was skipped.`;
    case "empty_canvas": return "This canvas has no readable Markdown pieces.";
    case "missing_image": return `${basename(warning.path)} is missing or not a valid image and was skipped.`;
    case "unresolved_image": return `${basename(warning.path)} references an image that was not found: ${warning.reference}.`;
    case "asset_overwritten": return `${warning.file_name} replaced a different file in the output folder.`;
    case "image_not_embedded": return `${basename(warning.path)} could not be embedded in the Word document.`;
  }
}

function ImageRow({ path, index, selected, onSelect }: { path: string; index: number; selected: boolean; onSelect: () => void }) {
  const unversioned = useUnversioned().has(path);
  const section = dirname(path).split("/").pop()?.replace(/-/g, " ") || "project";
  return (
    <li>
      <button type="button" onClick={onSelect} className={cn("flex w-full items-start gap-2 rounded-card px-2 py-2 text-left", selected ? "bg-soft" : "hover:bg-hover")}>
        <ImageIcon size={13} className="mt-1 shrink-0 text-faint" />
        <span className="mt-0.5 w-5 shrink-0 font-mono text-[10px] text-faint">{String(index + 1).padStart(2, "0")}</span>
        <span className="min-w-0 flex-1">
          <span className="flex items-center gap-1.5 text-[13px] font-semibold"><span className="truncate">{basename(path)}</span>{unversioned && <StatusDot tone="amber" title="Changes not yet in a version" />}</span>
          <span className="block truncate text-[10.5px] text-muted">{section} · image</span>
        </span>
      </button>
    </li>
  );
}

function Row({ path, index, selected, onSelect }: { path: string; index: number; selected: boolean; onSelect: () => void }) {
  if (isImage(path)) return <ImageRow path={path} index={index} selected={selected} onSelect={onSelect} />;
  return <DocRow path={path} index={index} selected={selected} onSelect={onSelect} />;
}

function DocRow({ path, index, selected, onSelect }: { path: string; index: number; selected: boolean; onSelect: () => void }) {
  const doc = useBookStore((s) => s.docs[path]);
  const active = useEditorStore((s) => s.tabs.find((t) => t.id === s.activeTabId)?.path === path);
  const unversioned = useUnversioned().has(path);
  const openFile = useOpenFile();
  const section = dirname(path).split("/").pop()?.replace(/-/g, " ") || "project";
  return (
    <li>
      <div
        onClick={() => { onSelect(); void openFile(path); }}
        role="button"
        className={cn("group relative flex cursor-pointer items-start gap-2 rounded-card px-2 py-2 transition-colors duration-150", selected || active ? "bg-soft" : "hover:bg-hover")}
      >
        {(selected || active) && <span className="absolute inset-y-2 left-0 w-[3px] rounded-r bg-accent" />}
        <FileText size={13} className="mt-1 shrink-0 text-faint" />
        <span className="mt-0.5 w-5 shrink-0 font-mono text-[10px] text-faint">{String(index + 1).padStart(2, "0")}</span>
        <span className="min-w-0 flex-1">
          <span className="flex items-center gap-1.5 text-[13px] font-semibold"><span className="truncate">{basename(path)}</span>{unversioned && <StatusDot tone="amber" />}</span>
          <span className="block truncate text-[11px] text-fg/80">{doc?.title ?? "…"}</span>
          <span className="block truncate text-[10.5px] text-muted">{section} · {doc?.words ?? 0} words</span>
        </span>
      </div>
    </li>
  );
}
