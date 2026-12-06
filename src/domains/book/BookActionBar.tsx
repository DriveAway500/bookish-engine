import { Check, ChevronDown, Download } from "lucide-react";
import { useBookStore, type ExportFormat } from "@/state";
import { Button } from "@/shared/ui/button";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "@/shared/ui/menu";

export function BookActionBar({
  onExport,
  folders,
  sourceFolder,
  onSourceChange,
}: {
  onExport: (f: ExportFormat) => void;
  folders: string[];
  sourceFolder: string | null;
  onSourceChange: (folder: string | null) => void;
}) {
  const empty = useBookStore((s) => s.readingOrder.length === 0 || s.orderLoading);
  return (
    <div className="flex h-12 shrink-0 items-center justify-between border-b border-border bg-bg px-5">
      <h2 className="text-[13px] font-semibold">Book</h2>
      <div className="flex items-center gap-2">
        <Menu>
          <MenuTrigger asChild>
            <button
              type="button"
              aria-label="Canvas graph"
              disabled={folders.length === 0}
              className="inline-flex h-8 max-w-[220px] items-center gap-2 rounded-input border border-border bg-field px-2 text-[12px] text-fg hover:bg-hover focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent disabled:pointer-events-none disabled:opacity-45"
            >
              <span className="truncate">{sourceFolder === null ? "Select a canvas" : sourceFolder === "" ? "Project root" : sourceFolder}</span>
              <ChevronDown size={13} className="shrink-0 text-muted" aria-hidden="true" />
            </button>
          </MenuTrigger>
          <MenuContent align="end" className="max-h-64 max-w-[min(320px,calc(100vw-2rem))] overflow-y-auto">
            {folders.map((folder) => (
              <MenuItem key={folder} onSelect={() => onSourceChange(folder)}>
                <span className="w-4 shrink-0">{sourceFolder === folder && <Check size={13} aria-hidden="true" />}</span>
                <span className="truncate">{folder === "" ? "Project root" : folder}</span>
              </MenuItem>
            ))}
          </MenuContent>
        </Menu>
        <Menu>
          <MenuTrigger asChild><Button disabled={empty || sourceFolder === null}><Download size={14} /> Export</Button></MenuTrigger>
          <MenuContent align="end">
            <MenuItem onSelect={() => onExport("markdown")}>Markdown…</MenuItem>
            <MenuItem onSelect={() => onExport("docx")}>Word document (DOCX)…</MenuItem>
          </MenuContent>
        </Menu>
      </div>
    </div>
  );
}
