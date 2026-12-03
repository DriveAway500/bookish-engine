import { useEffect, useMemo, useRef, useState } from "react";
import { Panel, PanelGroup, PanelResizeHandle } from "react-resizable-panels";
import { useBookStore, useProjectStore, useStructureStore, type ExportFormat } from "@/state";
import { usePanelSizes } from "@/hooks";
import { dirname, isCanvasMetadataPath } from "@/lib/paths";
import { BookActionBar } from "./BookActionBar";
import { ReadingOrder } from "./ReadingOrder";
import { Manuscript } from "./Manuscript";
import { ExportModal } from "./ExportModal";

export function BookDomain() {
  const { initial, onLayout } = usePanelSizes("book", [24, 76]);
  const [format, setFormat] = useState<ExportFormat | null>(null);
  const initialOrderRefresh = useRef(false);
  const requestedGraph = useRef<{
    folder: string | null;
    pieces: typeof canvasPieces;
    connections: typeof canvasConnections;
  }>({ folder: null, pieces: undefined, connections: undefined });
  const loaded = useBookStore((s) => s.loaded);
  const tree = useProjectStore((s) => s.tree);
  const structureFolder = useStructureStore((s) => s.selectedFolder);
  const sourceFolder = useBookStore((s) => s.sourceFolder);
  const orderFolder = useBookStore((s) => s.orderFolder);
  const orderLoading = useBookStore((s) => s.orderLoading);
  const selectSource = useBookStore((s) => s.selectSource);
  const refreshOrder = useBookStore((s) => s.refreshOrder);
  const canvas = useStructureStore((s) => s.selectedFolder === sourceFolder ? s.canvas : null);
  const canvasPieces = canvas?.pieces;
  const canvasConnections = canvas?.connections;
  const folders = useMemo(() => Array.from(new Set(
    tree.filter((entry) => entry.kind === "File" && isCanvasMetadataPath(entry.path)).map((entry) => dirname(entry.path)),
  )).sort((a, b) => a.localeCompare(b)), [tree]);

  useEffect(() => { if (!loaded) void useBookStore.getState().load(); }, [loaded]);

  useEffect(() => {
    if (!loaded) return;
    const target = sourceFolder && folders.includes(sourceFolder)
      ? sourceFolder
      : structureFolder && folders.includes(structureFolder)
        ? structureFolder
        : folders[0] ?? null;
    if (target !== sourceFolder) void selectSource(target);
    else if (target && (orderFolder !== target || !initialOrderRefresh.current) && !orderLoading) {
      initialOrderRefresh.current = true;
      void refreshOrder();
    }
  }, [folders, loaded, orderFolder, orderLoading, refreshOrder, selectSource, sourceFolder, structureFolder]);

  useEffect(() => {
    if (!sourceFolder || !canvasPieces || !canvasConnections || orderLoading) return;
    const previous = requestedGraph.current;
    if (previous.folder === sourceFolder && previous.pieces === canvasPieces && previous.connections === canvasConnections) return;
    requestedGraph.current = { folder: sourceFolder, pieces: canvasPieces, connections: canvasConnections };
    void refreshOrder();
  }, [canvasConnections, canvasPieces, orderLoading, refreshOrder, sourceFolder]);

  return (
    <div className="flex h-full flex-col">
      <BookActionBar onExport={setFormat} folders={folders} sourceFolder={sourceFolder} onSourceChange={selectSource} />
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
