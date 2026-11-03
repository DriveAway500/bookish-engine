import { useEffect, useState } from "react";
import { Panel, PanelGroup, PanelResizeHandle } from "react-resizable-panels";
import { useBookStore, type ExportFormat } from "@/state";
import { usePanelSizes } from "@/hooks";
import { BookActionBar } from "./BookActionBar";
import { ReadingOrder } from "./ReadingOrder";
import { Manuscript } from "./Manuscript";
import { ExportModal } from "./ExportModal";

export function BookDomain() {
  const { initial, onLayout } = usePanelSizes("book", [24, 76]);
  const [format, setFormat] = useState<ExportFormat | null>(null);
  const loaded = useBookStore((s) => s.loaded);
  useEffect(() => { if (!loaded) void useBookStore.getState().load(); }, [loaded]);
  return (
    <div className="flex h-full flex-col">
      <BookActionBar onExport={setFormat} />
      <div className="min-h-0 flex-1">
        <PanelGroup direction="horizontal" onLayout={onLayout}>
          <Panel defaultSize={initial[0]} minSize={16} maxSize={40} className="border-r border-border"><ReadingOrder /></Panel>
          <PanelResizeHandle className="resize-handle" />
          <Panel defaultSize={initial[1]} minSize={35} className="bg-canvas"><Manuscript /></Panel>
        </PanelGroup>
      </div>
      <ExportModal format={format} onClose={() => setFormat(null)} />
    </div>
  );
}
