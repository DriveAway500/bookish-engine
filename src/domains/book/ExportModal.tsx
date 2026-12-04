import { useBookStore, type ExportFormat } from "@/state";
import { useExportBook } from "@/hooks";
import { Dialog, DialogContent } from "@/shared/ui/dialog";
import { Button } from "@/shared/ui/button";
import { Spinner } from "@/shared/ui/misc";
import { Switch } from "@/shared/ui/switch";

export function ExportModal({ format, onClose }: { format: ExportFormat | null; onClose: () => void }) {
  const includeToc = useBookStore((s) => s.includeToc);
  const numberChapters = useBookStore((s) => s.numberChapters);
  const count = useBookStore((s) => s.readingOrder.length);
  const { exportBook, exporting } = useExportBook();
  return (
    <Dialog open={format !== null} onOpenChange={(v) => !v && onClose()}>
      {format && (
        <DialogContent title={format === "markdown" ? "Export as Markdown" : "Export as Word document"} description={`${count} document occurrences, in reading order.`} className="w-[min(440px,92vw)]">
          <div className="space-y-4 px-5 py-4">
            <Switch checked={includeToc} onCheckedChange={(v) => useBookStore.getState().setOptions({ includeToc: v })} label="Include table of contents" />
            <div><Switch checked={numberChapters} onCheckedChange={(v) => useBookStore.getState().setOptions({ numberChapters: v })} label="Number chapters" /></div>
            <div className="flex justify-end gap-2">
              <Button onClick={onClose}>Cancel</Button>
              <Button variant="primary" disabled={exporting} onClick={async () => { if (await exportBook(format)) onClose(); }}>{exporting && <Spinner />} Choose location and export</Button>
            </div>
          </div>
        </DialogContent>
      )}
    </Dialog>
  );
}
