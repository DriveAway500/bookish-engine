import { useEffect } from "react";
import { Panel, PanelGroup, PanelResizeHandle } from "react-resizable-panels";
import { useProjectStore, useStructureStore } from "@/state";
import { usePanelSizes, useSelectFolder } from "@/hooks";
import { FolderTree } from "./FolderTree";
import { Canvas } from "./Canvas";

/** Folder tree | Canvas. The editor (if open) is rendered by AppLayout beside this domain. */
export function StructureDomain() {
  const { initial, onLayout } = usePanelSizes("structure", [24, 76]);
  const selected = useStructureStore((s) => s.selectedFolder);
  const canvas = useStructureStore((s) => s.canvas);
  const treeReady = useProjectStore((s) => s.tree.length > 0);
  const selectFolder = useSelectFolder();

  // Restore the persisted folder once the tree is available (Bootstrap step 5).
  useEffect(() => { if (selected !== null && !canvas && treeReady) void selectFolder(selected); }, [selected, canvas, treeReady, selectFolder]);

  return (
    <PanelGroup direction="horizontal" onLayout={onLayout}>
      <Panel defaultSize={initial[0]} minSize={16} maxSize={40} className="border-r border-border"><FolderTree /></Panel>
      <PanelResizeHandle className="resize-handle" />
      <Panel defaultSize={initial[1]} minSize={30}><Canvas /></Panel>
    </PanelGroup>
  );
}
