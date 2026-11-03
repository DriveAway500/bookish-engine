import { BookOpen, Download, ListOrdered } from "lucide-react";
import { useBookStore, type ExportFormat } from "@/state";
import { Button } from "@/shared/ui/button";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "@/shared/ui/menu";

export function BookActionBar({ onExport }: { onExport: (f: ExportFormat) => void }) {
  const reordering = useBookStore((s) => s.draftOrder !== null);
  const readingView = useBookStore((s) => s.readingView);
  const empty = useBookStore((s) => s.readingOrder.length === 0);
  const s = useBookStore.getState;
  return (
    <div className="flex h-12 shrink-0 items-center justify-between border-b border-border bg-bg px-5">
      <h2 className="text-[13px] font-semibold">Book</h2>
      <div className="flex items-center gap-2">
        {reordering ? (
          <>
            <span className="mr-1 text-xs text-muted">Drag files, then save the new order.</span>
            <Button onClick={() => s().exitReorder(false)}>Cancel</Button>
            <Button variant="primary" onClick={() => s().exitReorder(true)}>Save order</Button>
          </>
        ) : (
          <>
            <Button disabled={empty} onClick={() => s().enterReorder()}><ListOrdered size={14} /> Order files</Button>
            <Menu>
              <MenuTrigger asChild><Button disabled={empty}><Download size={14} /> Export</Button></MenuTrigger>
              <MenuContent align="end">
                <MenuItem onSelect={() => onExport("markdown")}>Markdown…</MenuItem>
                <MenuItem onSelect={() => onExport("docx")}>Word document (DOCX)…</MenuItem>
              </MenuContent>
            </Menu>
            <Button variant={readingView ? "primary" : "secondary"} aria-pressed={readingView} onClick={() => s().toggleReadingView()}><BookOpen size={14} /> Preview</Button>
          </>
        )}
      </div>
    </div>
  );
}
