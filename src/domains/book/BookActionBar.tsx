import { BookOpen, Download } from "lucide-react";
import { useBookStore, type ExportFormat } from "@/state";
import { Button } from "@/shared/ui/button";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "@/shared/ui/menu";

/** `<option>` values: the project root is the empty folder name, so folders carry a prefix. */
const NONE = "none";
const DIR = "dir:";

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
  const readingView = useBookStore((s) => s.readingView);
  const empty = useBookStore((s) => s.readingOrder.length === 0 || s.orderLoading);
  return (
    <div className="flex h-12 shrink-0 items-center justify-between border-b border-border bg-bg px-5">
      <h2 className="text-[13px] font-semibold">Book</h2>
      <div className="flex items-center gap-2">
        <label className="sr-only" htmlFor="book-source-folder">Canvas graph</label>
        <select
          id="book-source-folder"
          value={sourceFolder === null ? NONE : `${DIR}${sourceFolder}`}
          onChange={(event) => onSourceChange(event.target.value === NONE ? null : event.target.value.slice(DIR.length))}
          disabled={folders.length === 0}
          className="h-8 max-w-[220px] rounded-input border border-border bg-field px-2 text-[12px] text-fg"
        >
          <option value={NONE}>Select a canvas</option>
          {folders.map((folder) => <option key={folder} value={`${DIR}${folder}`}>{folder === "" ? "Project root" : folder}</option>)}
        </select>
        <Menu>
          <MenuTrigger asChild><Button disabled={empty || sourceFolder === null}><Download size={14} /> Export</Button></MenuTrigger>
          <MenuContent align="end">
            <MenuItem onSelect={() => onExport("markdown")}>Markdown…</MenuItem>
            <MenuItem onSelect={() => onExport("docx")}>Word document (DOCX)…</MenuItem>
          </MenuContent>
        </Menu>
        <Button disabled={empty || sourceFolder === null} variant={readingView ? "primary" : "secondary"} aria-pressed={readingView} onClick={() => useBookStore.getState().toggleReadingView()}><BookOpen size={14} /> Preview</Button>
      </div>
    </div>
  );
}
