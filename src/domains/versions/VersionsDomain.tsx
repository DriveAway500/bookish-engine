import { useEffect } from "react";
import { Panel, PanelGroup, PanelResizeHandle } from "react-resizable-panels";
import { useVersionsStore } from "@/state";
import { usePanelSizes } from "@/hooks";
import { CommitTree } from "./CommitTree";
import { CommitDetail } from "./CommitDetail";
import { CreateVersionModal } from "./CreateVersionModal";

export function VersionsDomain() {
  const { initial, onLayout } = usePanelSizes("versions", [34, 66]);
  useEffect(() => { void useVersionsStore.getState().loadLog({ reset: true }); }, []);
  return (
    <div className="h-full">
      <PanelGroup direction="horizontal" onLayout={onLayout}>
        <Panel defaultSize={initial[0]} minSize={22} maxSize={50} className="border-r border-border"><CommitTree /></Panel>
        <PanelResizeHandle className="resize-handle" />
        <Panel defaultSize={initial[1]} minSize={35}><CommitDetail /></Panel>
      </PanelGroup>
      <CreateVersionModal />
    </div>
  );
}