import { useEffect, useRef, useState } from "react";
import { Panel, PanelGroup, PanelResizeHandle } from "react-resizable-panels";
import { useEditorStore, useUiConfigStore } from "@/state";
import { DomainSidebar } from "@/shared/layout/DomainSidebar";
import { TopBar } from "@/shared/layout/TopBar";
import { TabsBar } from "@/shared/layout/TabsBar";
import { ErrorBanner } from "@/shared/layout/ErrorBanner";
import { ConflictModal } from "@/shared/layout/ConflictModal";
import { EditorPanel } from "@/shared/editor/EditorPanel";
import { StructureDomain } from "@/domains/structure/StructureDomain";
import { VersionsDomain } from "@/domains/versions/VersionsDomain";
import { BookDomain } from "@/domains/book/BookDomain";

const MIN_EDITOR_PX = 300;

/** Persistent chrome (layers 0–2) + domain area (3) + global editor (4). Only layer 3 changes with the domain. */
export function AppLayout() {
  const domain = useUiConfigStore((s) => s.domain);
  const editorVisible = useUiConfigStore((s) => s.editorVisible);
  const maximized = useUiConfigStore((s) => s.editorMaximized);
  const editorWidth = useUiConfigStore((s) => s.editorWidth);
  const hasTab = useEditorStore((s) => s.activeTabId !== null);
  const editorOpen = editorVisible && hasTab;

  const host = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useEffect(() => {
    const el = host.current; if (!el) return;
    const ro = new ResizeObserver(() => setWidth(el.clientWidth)); ro.observe(el); setWidth(el.clientWidth);
    return () => ro.disconnect();
  }, []);

  const pct = (px: number) => (width ? Math.min(75, Math.max(15, (px / width) * 100)) : 30);
  const DomainView = { structure: StructureDomain, versions: VersionsDomain, book: BookDomain }[domain];

  return (
    <div className="flex h-full">
      <DomainSidebar />
      <div className="flex min-w-0 flex-1 flex-col">
        <TopBar />
        <TabsBar />
        <ErrorBanner />
        <div ref={host} className="min-h-0 flex-1">
          {editorOpen && maximized ? (
            <EditorPanel />
          ) : (
            <PanelGroup direction="horizontal">
              <Panel id="domain" order={1} minSize={25}><DomainView /></Panel>
              {editorOpen && (
                <>
                  <PanelResizeHandle className="resize-handle" />
                  <Panel
                    id="editor" order={2} defaultSize={pct(editorWidth)} minSize={pct(MIN_EDITOR_PX)} maxSize={70}
                    onResize={(size) => { if (width) useUiConfigStore.getState().setEditorWidth((size / 100) * width); }}
                  >
                    <EditorPanel />
                  </Panel>
                </>
              )}
            </PanelGroup>
          )}
        </div>
      </div>
      <ConflictModal />
    </div>
  );
}
