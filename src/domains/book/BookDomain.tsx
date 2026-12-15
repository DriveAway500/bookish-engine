import { useEffect, useMemo, useRef, useState } from "react";
import { Panel, PanelGroup, PanelResizeHandle } from "react-resizable-panels";
import { useBookStore, useEditorStore, useProjectStore, useStructureStore, type ExportFormat } from "@/state";
import { usePanelSizes } from "@/hooks";
import { canvasFolders } from "@/lib/paths";
import { BookActionBar } from "./BookActionBar";
import { ReadingOrder } from "./ReadingOrder";
import { Manuscript } from "./Manuscript";
import { ExportModal } from "./ExportModal";

export function BookDomain() {
  const { initial, onLayout } = usePanelSizes("book", [24, 76]);
  const [format, setFormat] = useState<ExportFormat | null>(null);
  const [selection, setSelection] = useState({ occurrence: null as number | null, request: 0 });
  const selectOccurrence = (occurrence: number) => setSelection((current) => ({ occurrence, request: current.request + 1 }));
  // Preview clicks mark the item without asking for a scroll.
  const markOccurrence = (occurrence: number) => setSelection((current) => ({ ...current, occurrence }));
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
  const readingOrder = useBookStore((s) => s.readingOrder);
  const orderFolder = useBookStore((s) => s.orderFolder);
  const orderLoading = useBookStore((s) => s.orderLoading);
  const selectSource = useBookStore((s) => s.selectSource);
  const refreshOrder = useBookStore((s) => s.refreshOrder);
  const canvas = useStructureStore((s) => s.selectedFolder === sourceFolder ? s.canvas : null);
  const activePath = useEditorStore((s) => s.tabs.find((tab) => tab.id === s.activeTabId)?.path ?? null);
  // Only one row is highlighted: the clicked occurrence, or else the first one of the open file.
  const highlighted = selection.occurrence ?? (activePath === null ? -1 : readingOrder.indexOf(activePath));
  const canvasPieces = canvas?.pieces;
  const canvasConnections = canvas?.connections;
  const folders = useMemo(() => canvasFolders(tree), [tree]);

  useEffect(() => { if (!loaded) void useBookStore.getState().load(); }, [loaded]);

  // An occurrence index only has meaning within one reading-order snapshot. Clear the selection
  // when the source/order changes so a previous index cannot point at a different file.
  useEffect(() => {
    setSelection((current) => ({ ...current, occurrence: null }));
  }, [sourceFolder, readingOrder]);

  // Switching to another file (tabs, search, etc.) drops a selection that points elsewhere.
  useEffect(() => {
    const order = useBookStore.getState().readingOrder;
    setSelection((current) => current.occurrence === null || order[current.occurrence] === activePath
      ? current
      : { ...current, occurrence: null });
  }, [activePath]);

  useEffect(() => {
    if (!loaded) return;
    const target = sourceFolder !== null && folders.includes(sourceFolder)
      ? sourceFolder
      : structureFolder !== null && folders.includes(structureFolder)
        ? structureFolder
        : folders[0] ?? null;
    if (target !== sourceFolder) void selectSource(target);
    else if (target !== null && (orderFolder !== target || !initialOrderRefresh.current) && !orderLoading) {
      initialOrderRefresh.current = true;
      void refreshOrder();
    }
  }, [folders, loaded, orderFolder, orderLoading, refreshOrder, selectSource, sourceFolder, structureFolder]);

  useEffect(() => {
    if (sourceFolder === null || !canvasPieces || !canvasConnections || orderLoading) return;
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
          <Panel defaultSize={initial[0]} minSize={16} maxSize={40} className="border-r border-border"><ReadingOrder selectedOccurrence={highlighted} onSelectOccurrence={selectOccurrence} /></Panel>
          <PanelResizeHandle className="resize-handle" />
          <Panel defaultSize={initial[1]} minSize={35} className="bg-canvas"><Manuscript selectedOccurrence={selection.occurrence} scrollRequest={selection.request} onSelectOccurrence={markOccurrence} /></Panel>
        </PanelGroup>
      </div>
      <ExportModal format={format} onClose={() => setFormat(null)} />
    </div>
  );
}
